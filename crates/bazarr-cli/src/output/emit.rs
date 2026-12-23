//! Owned command results and their single output emitter.
//!
//! Every value is redacted before it is written: JSON from the redacted
//! model, table and CSV cells from the redacted cells.

use std::io::{self, Write};

use bazarr_catalog::{Receipt, ReceiptIds};
use bazarr_core::models::HistoryStats;
use serde::Serialize;
use serde::ser::SerializeMap;

use crate::error::CliError;

use super::{
    ListView, OutputFormat, Presentation, Redactor, TableWidth, cell, write_csv, write_json,
    write_line, write_table_or_empty,
};

/// An owned response whose presentations are built only when requested.
pub(crate) trait Render {
    fn json(&self, out: &mut dyn Write, redactor: Redactor<'_>) -> io::Result<()>;
    fn csv(&self, out: &mut dyn Write, redactor: Redactor<'_>) -> io::Result<()>;
    fn table(&self, out: &mut dyn Write, presentation: Presentation<'_>) -> io::Result<()>;
}

struct ListModel<J, M: ?Sized + 'static, const N: usize> {
    model: J,
    view: &'static ListView<M, N>,
    items: fn(&J) -> &M,
}

impl<J, M: ?Sized, const N: usize> ListModel<J, M, N> {
    fn rows(&self, redactor: Redactor<'_>) -> io::Result<Vec<Vec<String>>> {
        let rows: Vec<Vec<String>> = (self.view.rows)((self.items)(&self.model))
            .into_iter()
            .map(Vec::from)
            .collect();
        redactor.redact_cells(&rows)
    }
}

impl<J: Serialize, M: ?Sized, const N: usize> Render for ListModel<J, M, N> {
    fn json(&self, mut out: &mut dyn Write, redactor: Redactor<'_>) -> io::Result<()> {
        write_json(&mut out, &redactor.redact(&self.model)?)
    }

    fn csv(&self, mut out: &mut dyn Write, redactor: Redactor<'_>) -> io::Result<()> {
        write_csv(&mut out, &self.view.headers, &self.rows(redactor)?)
    }

    fn table(&self, mut out: &mut dyn Write, presentation: Presentation<'_>) -> io::Result<()> {
        write_table_or_empty(
            &mut out,
            &self.view.headers,
            self.rows(presentation.redactor)?,
            self.view.empty,
            presentation.width,
        )
    }
}

struct DetailModel<J, const N: usize> {
    model: J,
    csv: fn(&J) -> ([&'static str; N], Vec<String>),
    detail: fn(&J, bool) -> String,
}

impl<J: Serialize, const N: usize> Render for DetailModel<J, N> {
    fn json(&self, mut out: &mut dyn Write, redactor: Redactor<'_>) -> io::Result<()> {
        write_json(&mut out, &redactor.redact(&self.model)?)
    }

    fn csv(&self, mut out: &mut dyn Write, redactor: Redactor<'_>) -> io::Result<()> {
        let (headers, row) = (self.csv)(&self.model);
        write_csv(&mut out, &headers, &[redactor.redact_cells(&row)?])
    }

    fn table(&self, mut out: &mut dyn Write, presentation: Presentation<'_>) -> io::Result<()> {
        let detail = (self.detail)(&self.model, presentation.color);
        write_line(&mut out, &presentation.redactor.redact_cells(&detail)?)
    }
}

/// How a run that printed its result ends.
pub(crate) enum Status {
    /// The work is done.
    Done,
    /// Bazarr only queued a job for the work.
    Queued,
    /// The command ran, but what it checked failed.
    Failed(CliError),
}

/// A complete command result, rendered only after dispatch finishes.
pub(crate) enum Outcome {
    Receipt(Receipt),
    List {
        render: Box<dyn Render>,
        footer: Option<String>,
    },
    Detail(Box<dyn Render>),
    HistoryStats(HistoryStats),
    Webhook {
        detail: Box<Outcome>,
        success: bool,
    },
    Script(Vec<u8>),
}

impl Outcome {
    /// Owns the JSON model, projecting its list data only for table or CSV.
    pub(crate) fn list<J: Serialize + 'static, M: ?Sized, const N: usize>(
        view: &'static ListView<M, N>,
        model: J,
        items: fn(&J) -> &M,
        footer: Option<String>,
    ) -> Self {
        Self::List {
            render: Box::new(ListModel { model, view, items }),
            footer,
        }
    }

    /// Owns a singleton and defers CSV and detail shaping until emission.
    pub(crate) fn detail<J: Serialize + 'static, const N: usize>(
        model: J,
        csv: fn(&J) -> ([&'static str; N], Vec<String>),
        detail: fn(&J, bool) -> String,
    ) -> Self {
        Self::Detail(Box::new(DetailModel { model, csv, detail }))
    }

    /// What the run reports on stderr once stdout is flushed: a failed
    /// check or a queued write.
    pub(crate) fn status(&self) -> Status {
        match self {
            Self::Webhook { success: false, .. } => Status::Failed(CliError::CheckFailed(
                "external webhook test failed".to_owned(),
            )),
            Self::Receipt(receipt) if receipt.queued() => Status::Queued,
            Self::Receipt(_)
            | Self::List { .. }
            | Self::Detail(_)
            | Self::HistoryStats(_)
            | Self::Webhook { .. }
            | Self::Script(_) => Status::Done,
        }
    }
}

/// Renders one outcome into the supplied writer, propagating every write error.
pub(crate) fn emit(
    outcome: &Outcome,
    presentation: Presentation<'_>,
    out: &mut impl Write,
) -> io::Result<()> {
    let redactor = presentation.redactor;
    match outcome {
        Outcome::Receipt(receipt) => match presentation.format {
            OutputFormat::Json => write_json(out, &ContractOrder::new(receipt, redactor)?),
            OutputFormat::Csv => write_csv(
                out,
                &RECEIPT_HEADERS,
                &[redactor.redact_cells(&receipt_row(receipt))?],
            ),
            OutputFormat::Table => write_line(out, &redactor.redact_cells(&receipt_card(receipt))?),
        },
        Outcome::List { render, footer } => {
            emit_model(render.as_ref(), presentation, out)?;
            if let (OutputFormat::Table, Some(footer)) = (presentation.format, footer) {
                write_line(out, footer)?;
            }
            Ok(())
        }
        Outcome::Detail(render) => emit_model(render.as_ref(), presentation, out),
        Outcome::HistoryStats(stats) => emit_stats(stats, presentation, out),
        Outcome::Webhook { detail, .. } => emit(detail, presentation, out),
        Outcome::Script(bytes) => out.write_all(bytes),
    }
}

/// A redacted receipt, written with its keys in contract order rather than
/// the sorted order redaction leaves them in.
struct ContractOrder {
    keys: Vec<&'static str>,
    fields: serde_json::Map<String, serde_json::Value>,
}

impl ContractOrder {
    fn new(receipt: &Receipt, redactor: Redactor<'_>) -> io::Result<Self> {
        let serde_json::Value::Object(fields) = redactor.redact(receipt)?.into_value() else {
            return Err(io::Error::other("a receipt serialises as an object"));
        };
        let keys = ["operation"]
            .into_iter()
            .chain(receipt.ids().key())
            .chain(["count", "queued"])
            .collect();
        Ok(Self { keys, fields })
    }
}

impl Serialize for ContractOrder {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.keys.len()))?;
        for key in &self.keys {
            if let Some(value) = self.fields.get(*key) {
                map.serialize_entry(key, value)?;
            }
        }
        map.end()
    }
}

const RECEIPT_HEADERS: [&str; 4] = ["operation", "ids", "count", "queued"];

/// One CSV row: the ids `;`-joined so they stay in one field.
fn receipt_row(receipt: &Receipt) -> Vec<String> {
    vec![
        receipt.operation().to_owned(),
        receipt.ids().values().join(";"),
        receipt.count().to_string(),
        receipt.queued().to_string(),
    ]
}

/// One line: whether the work is done or only queued, the operation, and
/// what it ran on, such as `Done set_profile for series 1, 2`.
fn receipt_card(receipt: &Receipt) -> String {
    let state = if receipt.queued() { "Queued" } else { "Done" };
    let mut card = format!("{state} {}", receipt.operation());
    let ids = receipt.ids();
    if let Some(noun) = noun(ids) {
        card = format!("{card} for {noun} {}", ids.values().join(", "));
    }
    card
}

/// Names what a receipt's ids are, in the number they come in.
fn noun(ids: &ReceiptIds) -> Option<&'static str> {
    let one = ids.len() == 1;
    let pick = |single, plural| Some(if one { single } else { plural });
    match ids {
        ReceiptIds::None => None,
        ReceiptIds::Series(_) => Some("series"),
        ReceiptIds::Movies(_) => pick("movie", "movies"),
        ReceiptIds::Episodes(_) => pick("episode", "episodes"),
        ReceiptIds::Jobs(_) => pick("job", "jobs"),
        ReceiptIds::Tasks(_) => pick("task", "tasks"),
        ReceiptIds::Queues(_) => pick("queue", "queues"),
        ReceiptIds::Backups(_) => pick("backup", "backups"),
        ReceiptIds::Announcements(_) => pick("announcement", "announcements"),
        ReceiptIds::Subtitles(_) => pick("subtitle", "subtitles"),
    }
}

fn emit_model(
    model: &dyn Render,
    presentation: Presentation<'_>,
    out: &mut impl Write,
) -> io::Result<()> {
    match presentation.format {
        OutputFormat::Json => model.json(out, presentation.redactor),
        OutputFormat::Csv => model.csv(out, presentation.redactor),
        OutputFormat::Table => model.table(out, presentation),
    }
}

const STATS_HEADERS: [&str; 2] = ["Date", "Count"];

/// Statistics hold only dates and counts, so their table and CSV cells come
/// straight from the typed points.
fn emit_stats(
    stats: &HistoryStats,
    presentation: Presentation<'_>,
    out: &mut impl Write,
) -> io::Result<()> {
    match presentation.format {
        OutputFormat::Json => write_json(out, &presentation.redactor.redact(stats)?)?,
        OutputFormat::Csv => {
            let headers = ["Type", "Date", "Count"];
            let mut rows: Vec<Vec<String>> = Vec::new();
            for point in stats.series.iter().flatten() {
                rows.push(vec![
                    "series".to_string(),
                    cell(point.date.as_ref()),
                    cell(point.count.as_ref()),
                ]);
            }
            for point in stats.movies.iter().flatten() {
                rows.push(vec![
                    "movies".to_string(),
                    cell(point.date.as_ref()),
                    cell(point.count.as_ref()),
                ]);
            }
            write_csv(out, &headers, &rows)?;
        }
        OutputFormat::Table => emit_stats_table(stats, presentation.width, out)?,
    }
    Ok(())
}

fn emit_stats_table(
    stats: &HistoryStats,
    width: TableWidth,
    out: &mut impl Write,
) -> io::Result<()> {
    write_line(out, "Series")?;
    write_table_or_empty(
        out,
        &STATS_HEADERS,
        stat_rows(stats.series.as_deref().unwrap_or_default()),
        "No series history in this window.",
        width,
    )?;
    write_line(out, "")?;
    write_line(out, "Movies")?;
    write_table_or_empty(
        out,
        &STATS_HEADERS,
        stat_rows(stats.movies.as_deref().unwrap_or_default()),
        "No movie history in this window.",
        width,
    )
}

fn stat_rows(points: &[bazarr_core::models::HistoryStatPoint]) -> Vec<Vec<String>> {
    points
        .iter()
        .map(|p| vec![cell(p.date.as_ref()), cell(p.count.as_ref())])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::plain;

    // Deliberately not Clone: emitting any format must work with an owned model.
    #[derive(Serialize)]
    struct Model {
        name: String,
    }

    fn model() -> Model {
        Model {
            name: "Ann".to_string(),
        }
    }

    fn render(outcome: &Outcome, format: OutputFormat) -> Vec<u8> {
        let mut out = Vec::new();
        emit(outcome, plain(format), &mut out).unwrap();
        out
    }

    #[test]
    fn list_json_never_shapes_rows() {
        const VIEW: ListView<Model, 1> = ListView {
            headers: ["Name"],
            rows: |_| panic!("JSON shaped list rows"),
            empty: "No names.",
        };
        let outcome = Outcome::list(&VIEW, model(), |model| model, None);
        assert_eq!(
            render(&outcome, OutputFormat::Json),
            b"{\n  \"name\": \"Ann\"\n}\n"
        );
    }

    #[test]
    fn detail_json_never_shapes_csv_or_renders_table() {
        let outcome = Outcome::detail::<_, 1>(
            model(),
            |_| panic!("JSON shaped detail CSV"),
            |_, _| panic!("JSON rendered a detail table"),
        );
        assert_eq!(
            render(&outcome, OutputFormat::Json),
            b"{\n  \"name\": \"Ann\"\n}\n"
        );
    }

    #[test]
    fn detail_csv_never_renders_table() {
        let outcome = Outcome::detail(
            model(),
            |model| (["Name"], vec![model.name.clone()]),
            |_, _| panic!("CSV rendered a detail table"),
        );
        assert_eq!(render(&outcome, OutputFormat::Csv), b"Name\nAnn\n");
    }

    #[test]
    fn detail_table_never_shapes_csv() {
        let outcome = Outcome::detail::<_, 1>(
            model(),
            |_| panic!("Table shaped detail CSV"),
            |model, _| model.name.clone(),
        );
        assert_eq!(render(&outcome, OutputFormat::Table), b"Ann\n");
    }

    #[test]
    fn list_table_and_csv_never_serialize_json() {
        struct NoJson;

        impl Serialize for NoJson {
            fn serialize<S: serde::Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom("unexpected JSON serialization"))
            }
        }

        const VIEW: ListView<NoJson, 1> = ListView {
            headers: ["Name"],
            rows: |_| vec![["Ann".to_string()]],
            empty: "No names.",
        };
        let outcome = Outcome::list(&VIEW, NoJson, |model| model, None);
        assert_eq!(render(&outcome, OutputFormat::Csv), b"Name\nAnn\n");
        assert_eq!(
            render(&outcome, OutputFormat::Table),
            b"+------+\n| Name |\n+======+\n| Ann  |\n+------+\n"
        );
    }
}
