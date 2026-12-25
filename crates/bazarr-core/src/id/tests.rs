use super::contract::id_contract;
use crate::{
    Error, models::EpisodeId, models::JobId, models::MediaId, models::MovieId, models::ProfileId,
    models::SeriesId,
};
use serde::Deserialize;
use serde_json::json;

id_contract!(series_id, SeriesId, "series_id");
id_contract!(episode_id, EpisodeId, "episode_id");
id_contract!(movie_id, MovieId, "movie_id");
id_contract!(media_id, MediaId, "id");
id_contract!(profile_id, ProfileId, "profile_id");
id_contract!(job_id, JobId, "job_id");

#[cfg(feature = "schema")]
#[test]
fn schema_is_an_inline_positive_integer() {
    let optional = serde_json::to_value(schemars::schema_for!(Option<SeriesId>)).unwrap();
    assert!(optional.get("$defs").is_none(), "{optional}");
    let required = serde_json::to_value(schemars::schema_for!(SeriesId)).unwrap();
    assert_eq!(required["type"], json!("integer"));
    assert_eq!(required["minimum"], json!(1));
}
