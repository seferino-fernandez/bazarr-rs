macro_rules! id_contract {
    ($test:ident, $id:ident, $field:literal) => {
        mod $test {
            use super::*;
            use std::assert_matches;

            #[derive(Debug, Deserialize)]
            struct Optional {
                #[serde(default, with = "crate::id::zero_as_none")]
                id: Option<$id>,
            }

            #[test]
            fn parses_a_positive_integer() {
                let id: $id = "12".parse().unwrap();
                assert_eq!(id.get(), 12);
                assert_eq!(id.to_string(), "12");
            }

            #[test]
            fn rejects_zero_negative_and_non_numeric_text() {
                for text in ["0", "-1", "x"] {
                    let err = text.parse::<$id>().unwrap_err();
                    assert_matches!(err, Error::InvalidInput { field: $field, .. }, "{text}");
                    let message = err.to_string();
                    assert!(message.contains("must be a positive integer"), "{text}: {message}");
                }
            }

            #[test]
            fn try_from_rejects_non_positive_values() {
                assert_eq!($id::try_from(7_i64).unwrap(), $id::new(7).unwrap());
                $id::try_from(0_i64).unwrap_err();
                $id::try_from(-3_i64).unwrap_err();
                assert!($id::new(0).is_none());
            }

            #[test]
            fn serializes_as_an_integer_and_rejects_zero_when_required() {
                let id = $id::new(12).unwrap();
                assert_eq!(serde_json::to_value(id).unwrap(), json!(12));
                assert_eq!(serde_json::from_value::<$id>(json!(12)).unwrap(), id);
                serde_json::from_value::<$id>(json!(0)).unwrap_err();
                serde_json::from_value::<$id>(json!(-1)).unwrap_err();
            }

            #[test]
            fn an_optional_id_reads_zero_null_and_absence_as_none() {
                for body in [json!({ "id": 0 }), json!({ "id": null }), json!({})] {
                    let decoded: Optional = serde_json::from_value(body.clone()).unwrap();
                    assert_eq!(decoded.id, None, "{body}");
                }
                let decoded: Optional = serde_json::from_value(json!({ "id": 5 })).unwrap();
                assert_eq!(decoded.id, $id::new(5));
                serde_json::from_value::<Optional>(json!({ "id": -2 })).unwrap_err();
            }
        }
    };
}

pub(crate) use id_contract;
