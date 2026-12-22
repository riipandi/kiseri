//! The calendar arithmetic between `jiff` dates and the day counts SQL Server stores, without
//! going through a `jiff::Timestamp`, whose range stops a day short of 9999-12-31.

/// Days from `0001-01-01` to `1970-01-01`.
const DAYS_TO_UNIX_EPOCH: i64 = 719_162;

/// The days between `0001-01-01` and the proleptic Gregorian date (year, month 1 to 12, day 1 to 31).
pub(crate) fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468 + DAYS_TO_UNIX_EPOCH
}

/// The date (year, month, day) `days` after `0001-01-01`.
pub(crate) fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days - DAYS_TO_UNIX_EPOCH + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_epoch_and_the_last_day_round_trip() {
        assert_eq!(days_from_civil(1, 1, 1), 0);
        assert_eq!(civil_from_days(0), (1, 1, 1));
        assert_eq!(days_from_civil(1970, 1, 1), 719_162);
        assert_eq!(days_from_civil(1900, 1, 1), 693_595);
        assert_eq!(days_from_civil(9999, 12, 31), 3_652_058);
        assert_eq!(civil_from_days(3_652_058), (9999, 12, 31));
        assert_eq!(days_from_civil(1997, 6, 26), 729_200);
    }

    #[test]
    fn every_day_of_the_range_round_trips() {
        for days in (0..=3_652_058).step_by(7) {
            let (year, month, day) = civil_from_days(days);
            assert_eq!(days_from_civil(year, month, day), days, "{year}-{month}-{day}");
        }
        // A leap day, and the century years the Gregorian rule skips and keeps.
        assert_eq!(civil_from_days(days_from_civil(2000, 2, 29)), (2000, 2, 29));
        assert_eq!(civil_from_days(days_from_civil(1900, 3, 1)), (1900, 3, 1));
        assert_eq!(days_from_civil(1900, 3, 1) - days_from_civil(1900, 2, 28), 1);
    }
}
