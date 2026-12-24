//! Decodes a window of a `{"data": [...]}` envelope's array without building
//! the rows outside it.

use serde::Deserialize;
use serde::de::{
    self, DeserializeOwned, DeserializeSeed, IgnoredAny, MapAccess, SeqAccess, Visitor,
};
use std::fmt;
use std::marker::PhantomData;

/// Decodes `{"data": [row, ...]}` and returns the rows in
/// `[start, start + length)` with the count of every row.
pub(crate) fn decode<T: DeserializeOwned>(
    body: &[u8],
    start: usize,
    length: usize,
) -> serde_json::Result<(Vec<T>, usize)> {
    let mut deserializer = serde_json::Deserializer::from_slice(body);
    let rows = Rows {
        start,
        length,
        row: PhantomData,
    };
    let window = Envelope(rows).deserialize(&mut deserializer)?;
    deserializer.end()?;
    Ok(window)
}

/// Names the envelope fields, so a field other than `data` is
/// skipped as the derived envelope does.
#[derive(Deserialize)]
#[serde(field_identifier, rename_all = "lowercase")]
enum Field {
    /// Names the `data` array.
    Data,
    /// Names any other field.
    #[serde(other)]
    Other,
}

/// Reads the `{"data": ...}` envelope with `Rows` for its array.
struct Envelope<T>(Rows<T>);

impl<'de, T: Deserialize<'de>> DeserializeSeed<'de> for Envelope<T> {
    type Value = (Vec<T>, usize);

    fn deserialize<D: de::Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_struct("Envelope", &["data"], self)
    }
}

impl<'de, T: Deserialize<'de>> Visitor<'de> for Envelope<T> {
    type Value = (Vec<T>, usize);

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("struct Envelope")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut rows = Some(self.0);
        let mut window = None;
        while let Some(field) = map.next_key()? {
            match field {
                Field::Data => {
                    let Some(seed) = rows.take() else {
                        return Err(de::Error::duplicate_field("data"));
                    };
                    window = Some(map.next_value_seed(seed)?);
                }
                Field::Other => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        window.ok_or_else(|| de::Error::missing_field("data"))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        // A derived struct also reads its fields as an array, `[[...]]`.
        seq.next_element_seed(self.0)?
            .ok_or_else(|| de::Error::invalid_length(0, &"struct Envelope with 1 element"))
    }
}

/// Reads an array of rows, building only the rows inside the window.
struct Rows<T> {
    /// Holds the offset of the first row to keep.
    start: usize,
    /// Holds the most rows to keep.
    length: usize,
    /// Names the row type.
    row: PhantomData<T>,
}

impl<'de, T: Deserialize<'de>> DeserializeSeed<'de> for Rows<T> {
    type Value = (Vec<T>, usize);

    fn deserialize<D: de::Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de, T: Deserialize<'de>> Visitor<'de> for Rows<T> {
    type Value = (Vec<T>, usize);

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a sequence")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let end = self.start.saturating_add(self.length);
        let mut rows = Vec::new();
        let mut total: usize = 0;
        loop {
            let present = if (self.start..end).contains(&total) {
                seq.next_element::<T>()?.map(|row| rows.push(row)).is_some()
            } else {
                seq.next_element::<IgnoredAny>()?.is_some()
            };
            if !present {
                break;
            }
            total = total.saturating_add(1);
        }
        Ok((rows, total))
    }
}
