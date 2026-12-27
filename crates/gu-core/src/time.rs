//! Dates and times: Unix seconds everywhere in GameUnite, local time only where a person or
//! another program reads it. The one place that knows the date library.

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};

/// Now, in Unix seconds.
pub fn now() -> i64 {
    Timestamp::now().as_second()
}

/// Now in local time, for a file name: `20261108-213000`.
pub fn stamp() -> String {
    ZonedDateTime::now().strftime("%Y%m%d-%H%M%S").to_string()
}

/// Unix seconds in local time, written as `format` says (`%d/%m %H:%M`).
pub fn local(ts: i64, format: &str) -> Option<String> {
    Some(zoned(ts)?.strftime(format).to_string())
}

/// A local date and time written as `format` says → Unix seconds.
pub fn from_local(text: &str, format: &str) -> Option<i64> {
    seconds(DateTime::strptime(format, text).ok()?)
}

/// ISO 8601 → Unix seconds: with an offset or `Z`, with or without a fraction; local time when
/// there is no offset, midnight when there is only a date.
pub fn from_iso(text: &str) -> Option<i64> {
    let text = text.trim();
    match text.parse::<Timestamp>() {
        Ok(t) => Some(t.as_second()),
        Err(_) => seconds(text.parse().ok()?),
    }
}

/// `YYYY-MM-DD` when that day exists.
pub fn day(year: i16, month: i8, day: i8) -> Option<String> {
    Some(Date::new(year, month, day).ok()?.to_string())
}

/// The next local day after `ts`, `minutes` after midnight, in Unix seconds.
pub fn next_day(ts: i64, minutes: i8) -> Option<i64> {
    let tomorrow = zoned(ts)?.date().tomorrow().ok()?;
    seconds(tomorrow.at(0, minutes, 0, 0))
}

fn zoned(ts: i64) -> Option<ZonedDateTime> {
    let t = Timestamp::from_second(ts).ok()?;
    Some(t.to_zoned_datetime(TimeZone::system()))
}

/// An hour the clocks go through twice is the first one, an hour they skip the one after.
fn seconds(local: DateTime) -> Option<i64> {
    let at = local.to_zoned_datetime(TimeZone::system()).ok()?;
    Some(at.timestamp().as_second())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_local_time_comes_back_the_same() {
        let format = "%Y%m%dT%H%M%S";
        let ts = from_local("20261108T213000", format).unwrap();
        assert_eq!(local(ts, format).as_deref(), Some("20261108T213000"));
        assert_eq!(local(ts, "%d/%m %H:%M").as_deref(), Some("08/11 21:30"));
        for bad in ["", "20261308T213000", "20261108", "20261108T213000Z"] {
            assert_eq!(from_local(bad, format), None, "{bad}");
        }
    }

    #[test]
    fn iso_dates_of_other_programs() {
        let utc = 1_714_595_400; // 1 May 2024, 20:30 UTC
        for text in [
            "2024-05-01T20:30:00Z",
            "2024-05-01T22:30:00+02:00",
            "2024-05-01T22:30:00+0200",
            // LaunchBox writes seven digits.
            "2024-05-01T22:30:00.1234567+02:00",
            " 2024-05-01T16:30:00-04:00 ",
        ] {
            assert_eq!(from_iso(text), Some(utc), "{text}");
        }
        let here = from_local("2024-05-01 20:30:00", "%Y-%m-%d %H:%M:%S");
        assert_eq!(from_iso("2024-05-01T20:30:00"), here);
        assert_eq!(from_iso("2024-05-01T20:30:00.0000000"), here);
        let midnight = from_local("2024-05-01 00:00:00", "%Y-%m-%d %H:%M:%S");
        assert_eq!(from_iso("2024-05-01"), midnight);
        for bad in ["", "yesterday", "2024-13-01", "2024-02-30T10:00:00"] {
            assert_eq!(from_iso(bad), None, "{bad}");
        }
    }

    #[test]
    fn days_that_exist() {
        assert_eq!(day(1996, 2, 29).as_deref(), Some("1996-02-29"));
        assert_eq!(day(1995, 2, 29), None);
        assert_eq!(day(1995, 0, 1), None);
    }

    #[test]
    fn the_next_day_starts_after_midnight() {
        let format = "%Y-%m-%d %H:%M";
        let evening = from_local("2026-12-31 23:59", format).unwrap();
        let next = next_day(evening, 5).unwrap();
        assert_eq!(local(next, format).as_deref(), Some("2027-01-01 00:05"));
    }

    #[test]
    fn a_stamp_is_a_file_name() {
        let s = stamp();
        assert_eq!(s.len(), 15, "{s}");
        assert!(s.bytes().all(|b| b.is_ascii_digit() || b == b'-'), "{s}");
        assert!((now() - from_local(&s, "%Y%m%d-%H%M%S").unwrap()).abs() < 5);
    }
}
