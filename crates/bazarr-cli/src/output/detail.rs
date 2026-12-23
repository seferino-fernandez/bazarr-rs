//! Vertical, sectioned detail rendering for single-resource views.
//!
//! A [`DetailView`] holds a title line plus ordered field groups and renders
//! them to a string, optionally with ANSI color: an unstyled title with dimmed
//! badges, then each group's bold cyan heading and its labels aligned to one
//! column.

use anstyle::{AnsiColor, Style};

/// One renderable block within a [`DetailView`].
enum Block {
    /// Aligned `label`/`value` pairs under an optional heading.
    Fields {
        heading: Option<String>,
        rows: Vec<(String, String)>,
    },
}

/// A reusable detail view: a title line (name + dim badges) plus field groups.
pub(crate) struct DetailView {
    title: String,
    badges: Vec<String>,
    blocks: Vec<Block>,
}

impl DetailView {
    /// Starts a detail view with the given title-line name.
    pub(crate) fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            badges: Vec::new(),
            blocks: Vec::new(),
        }
    }

    /// Appends a dim badge fragment to the title line.
    pub(crate) fn badge(&mut self, text: impl Into<String>) -> &mut Self {
        self.badges.push(text.into());
        self
    }

    /// Appends a field group (aligned `label`/`value` rows) under an optional heading.
    pub(crate) fn fields(
        &mut self,
        heading: Option<&str>,
        rows: Vec<(String, String)>,
    ) -> &mut Self {
        self.blocks.push(Block::Fields {
            heading: heading.map(ToString::to_string),
            rows,
        });
        self
    }

    /// Renders the whole view to a string with no trailing newline. With
    /// `color == false` no ANSI escapes are emitted (layout is exact/testable).
    pub(crate) fn render(&self, color: bool) -> String {
        let heading_style = Style::new().bold().fg_color(Some(AnsiColor::Cyan.into()));
        let badge_style = Style::new().dimmed();
        let mut lines: Vec<String> = Vec::new();

        let mut title = self.title.clone();
        for badge in &self.badges {
            title.push_str("   ");
            title.push_str(&styled(badge, badge_style, color));
        }
        lines.push(title);

        for block in &self.blocks {
            let Block::Fields { heading, rows } = block;
            if let Some(h) = heading {
                lines.push(styled(h, heading_style, color));
            }
            let label_w = rows
                .iter()
                .map(|(label, _)| label.chars().count())
                .max()
                .unwrap_or(0);
            for (label, value) in rows {
                let pad = " ".repeat(label_w.saturating_sub(label.chars().count()));
                lines.push(format!("  {label}{pad}  {value}"));
            }
        }

        lines.join("\n")
    }
}

/// Wraps `text` in `style` when `color`, else returns it unchanged.
fn styled(text: &str, style: Style, color: bool) -> String {
    if color {
        format!("{}{text}{}", style.render(), style.render_reset())
    } else {
        text.to_string()
    }
}

/// Appends a `label`/`value` field only when `value` is non-empty.
pub(crate) fn push_field(fields: &mut Vec<(String, String)>, label: &str, value: String) {
    if !value.is_empty() {
        fields.push((label.to_string(), value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_title_badges_and_fields_without_color() {
        let mut view = DetailView::new("BoJack Horseman (2014)");
        view.badge("Ended").badge("8.8");
        view.fields(
            None,
            vec![
                ("Network".to_string(), "Netflix".to_string()),
                ("Runtime".to_string(), "26 min".to_string()),
            ],
        );
        let out = view.render(false);
        assert!(!out.contains('\u{1b}'), "no ANSI when color is off");
        assert!(out.contains("BoJack Horseman (2014)   Ended   8.8"));
        assert!(out.contains("  Network  Netflix"));
        assert!(out.contains("  Runtime  26 min"));
        assert!(!out.ends_with('\n'), "no trailing newline");
    }

    #[test]
    fn color_emits_ansi_only_when_enabled() {
        let mut view = DetailView::new("X");
        view.fields(Some("Details"), vec![("A".to_string(), "b".to_string())]);
        assert!(view.render(true).contains('\u{1b}'));
        assert!(!view.render(false).contains('\u{1b}'));
    }

    #[test]
    fn push_field_skips_empty_keeps_present() {
        let mut fields: Vec<(String, String)> = Vec::new();
        push_field(&mut fields, "A", "x".to_string());
        push_field(&mut fields, "B", String::new());
        assert_eq!(fields, vec![("A".to_string(), "x".to_string())]);
    }
}
