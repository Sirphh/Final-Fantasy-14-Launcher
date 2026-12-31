//! Calendar dates as both interfaces show them, always in UTC.
use std::fmt;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const DAY: i64 = 86_400;

/// A day between the years 0 and 9999.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    year: i64,
    month: i64,
    day: i64,
}

impl Date {
    /// Reads "2026-12-31".
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('-');
        let mut number = |digits| {
            let part = parts.next().filter(|part| part.len() == digits)?;
            part.bytes()
                .all(|byte| byte.is_ascii_digit())
                .then(|| part.parse().ok())?
        };
        let (year, month, day) = (number(4)?, number(2)?, number(2)?);
        parts
            .next()
            .is_none()
            .then(|| Self::new(year, month, day))?
    }

    /// The day of a Unix time.
    pub fn from_unix(seconds: i64) -> Option<Self> {
        Self::from_days(seconds.div_euclid(DAY))
    }

    /// "Dec 31"
    pub fn short(self) -> String {
        format!("{} {}", MONTHS[self.month as usize - 1], self.day)
    }

    /// "Dec 31, 2026"
    pub fn long(self) -> String {
        format!("{}, {}", self.short(), self.year)
    }

    fn new(year: i64, month: i64, day: i64) -> Option<Self> {
        let date = Self { year, month, day };
        // Only a day that exists comes back unchanged.
        ((1..=12).contains(&month) && Self::from_days(date.days()) == Some(date)).then_some(date)
    }

    // Both conversions count from March, so that a leap day ends its year. See
    // https://howardhinnant.github.io/date_algorithms.html.
    fn days(self) -> i64 {
        let year = self.year - i64::from(self.month < 3);
        let (era, year) = (year.div_euclid(400), year.rem_euclid(400));
        let day = (153 * ((self.month + 9) % 12) + 2) / 5 + self.day - 1;
        era * 146_097 + year * 365 + year / 4 - year / 100 + day - 719_468
    }

    fn from_days(days: i64) -> Option<Self> {
        let days = days.checked_add(719_468)?;
        let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
        let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
        let day = day - (365 * year + year / 4 - year / 100);
        let month = (5 * day + 2) / 153;
        let day = day - (153 * month + 2) / 5 + 1;
        let month = (month + 2) % 12 + 1;
        let year = era * 400 + year + i64::from(month < 3);
        (0..=9999)
            .contains(&year)
            .then_some(Self { year, month, day })
    }
}

/// "2026-12-31"
impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// The minute of a Unix time, such as "2026-12-31 18:05 UTC".
pub fn minute(seconds: u64) -> Option<String> {
    let seconds = i64::try_from(seconds).ok()?;
    let minutes = seconds % DAY / 60;
    let date = Date::from_unix(seconds)?;
    Some(format!(
        "{date} {:02}:{:02} UTC",
        minutes / 60,
        minutes % 60
    ))
}

/// The Unix time of an HTTP date, such as "Thu, 31 Dec 2026 18:05:09 GMT".
pub(crate) fn from_http(text: &str) -> Option<i64> {
    let parts: Vec<_> = text.split_ascii_whitespace().collect();
    let [_, day, month, year, time, "GMT"] = parts[..] else {
        return None;
    };
    let month = MONTHS.iter().position(|name| *name == month)? + 1;
    let date = Date::parse(&format!("{year}-{month:02}-{day:0>2}"))?;
    let mut time = time.split(':').map(|part| part.parse::<u8>().ok());
    let mut unit = |limit| time.next()?.filter(|unit| *unit < limit).map(i64::from);
    let (hour, minute, second) = (unit(24)?, unit(60)?, unit(61)?);
    time.next()
        .is_none()
        .then(|| date.days() * DAY + hour * 3600 + minute * 60 + second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_read_and_print_like_a_calendar() {
        for (seconds, day, short, long) in [
            (0, "1970-01-01", "Jan 1", "Jan 1, 1970"),
            (-1, "1969-12-31", "Dec 31", "Dec 31, 1969"),
            (951_782_400, "2000-02-29", "Feb 29", "Feb 29, 2000"),
            (4_107_542_399, "2100-02-28", "Feb 28", "Feb 28, 2100"),
            (4_107_542_400, "2100-03-01", "Mar 1", "Mar 1, 2100"),
            (253_402_300_799, "9999-12-31", "Dec 31", "Dec 31, 9999"),
        ] {
            let date = Date::from_unix(seconds).unwrap();
            assert_eq!(date.to_string(), day);
            assert_eq!((date.short(), date.long()), (short.into(), long.into()));
            assert_eq!(Date::parse(day), Some(date));
        }
        assert_eq!(minute(1_798_740_309).unwrap(), "2026-12-31 18:05 UTC");
        // A page can name any number. It must neither overflow nor print years
        // that no label has room for.
        for seconds in [i64::MIN, -99_999_999_999, 253_402_300_800, i64::MAX] {
            assert_eq!(Date::from_unix(seconds), None, "{seconds}");
        }
        for seconds in [253_402_300_800, u64::MAX] {
            assert_eq!(minute(seconds), None, "{seconds}");
        }
        for text in [
            "",
            "2026",
            "2026-12",
            "2026-1-01",
            "2026-02-29",
            "2026-04-31",
            "2026-13-01",
            "2026-00-10",
            "2026-01-00",
            "2026-12-31-1",
            "2026-12-3a",
            "+026-12-31",
            "2026-é-01",
        ] {
            assert_eq!(Date::parse(text), None, "{text}");
        }
    }

    #[test]
    fn http_dates_become_unix_times() {
        for (text, seconds) in [
            ("Sun, 06 Nov 1994 08:49:37 GMT", Some(784_111_777)),
            ("Thu, 31 Dec 2026 18:05:09 GMT", Some(1_798_740_309)),
            ("Thu, 31 Dec 2026 18:05:09 PST", None),
            ("Thu, 31 Dec 2026 24:05:09 GMT", None),
            ("Thu, 31 Dec 2026 18:05 GMT", None),
            ("Thu, 32 Dec 2026 18:05:09 GMT", None),
            ("soon", None),
        ] {
            assert_eq!(from_http(text), seconds, "{text}");
        }
    }
}
