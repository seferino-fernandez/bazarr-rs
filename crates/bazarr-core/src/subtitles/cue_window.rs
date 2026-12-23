//! Decodes a window of a cue list's `data` array without building the
//! cues outside it.

use crate::models::{SubtitleCue, SubtitleCueWindow};
use serde::Deserialize;
use serde::de::{self, DeserializeSeed, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::fmt;

/// Decodes `{"data": [cue, ...]}`, keeping the cues in
/// `[start, start + length)` and counting every cue.
pub(super) fn decode(
    body: &[u8],
    start: usize,
    length: usize,
) -> serde_json::Result<SubtitleCueWindow> {
    let mut deserializer = serde_json::Deserializer::from_slice(body);
    let window = Envelope(Cues { start, length }).deserialize(&mut deserializer)?;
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

/// Reads the `{"data": ...}` envelope with `Cues` for its array.
struct Envelope(Cues);

impl<'de> DeserializeSeed<'de> for Envelope {
    type Value = SubtitleCueWindow;

    fn deserialize<D: de::Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_struct("Envelope", &["data"], self)
    }
}

impl<'de> Visitor<'de> for Envelope {
    type Value = SubtitleCueWindow;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("struct Envelope")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut cues = Some(self.0);
        let mut window = None;
        while let Some(field) = map.next_key()? {
            match field {
                Field::Data => {
                    let Some(seed) = cues.take() else {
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

/// Reads a cue array, building only the cues inside the window.
struct Cues {
    /// Holds the offset of the first cue to keep.
    start: usize,
    /// Holds the most cues to keep.
    length: usize,
}

impl<'de> DeserializeSeed<'de> for Cues {
    type Value = SubtitleCueWindow;

    fn deserialize<D: de::Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de> Visitor<'de> for Cues {
    type Value = SubtitleCueWindow;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a sequence")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let end = self.start.saturating_add(self.length);
        let mut cues = Vec::new();
        let mut total: usize = 0;
        loop {
            let present = if (self.start..end).contains(&total) {
                seq.next_element::<SubtitleCue>()?
                    .map(|cue| cues.push(cue))
                    .is_some()
            } else {
                seq.next_element::<IgnoredAny>()?.is_some()
            };
            if !present {
                break;
            }
            total = total.saturating_add(1);
        }
        Ok(SubtitleCueWindow { cues, total })
    }
}
