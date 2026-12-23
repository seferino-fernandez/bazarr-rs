use super::parse_retry_after;
use std::time::{Duration, SystemTime};

#[test]
fn retry_after_delta_seconds_is_the_delay() {
    assert_eq!(
        parse_retry_after("120", SystemTime::now()),
        Some(Duration::from_secs(120))
    );
}

#[test]
fn retry_after_date_in_the_past_is_no_delay() {
    assert_eq!(
        parse_retry_after("Wed, 21 Oct 2015 07:28:00 GMT", SystemTime::now()),
        Some(Duration::ZERO)
    );
}

#[test]
fn retry_after_date_in_the_future_is_the_time_until_it() {
    // 2015-10-21T07:27:00Z, one minute before the header's date.
    let now = SystemTime::UNIX_EPOCH + Duration::from_mins(24_090_207);
    assert_eq!(
        parse_retry_after("Wed, 21 Oct 2015 07:28:00 GMT", now),
        Some(Duration::from_secs(60))
    );
}

#[test]
fn retry_after_that_is_neither_form_is_ignored() {
    assert_eq!(parse_retry_after("soon", SystemTime::now()), None);
}
