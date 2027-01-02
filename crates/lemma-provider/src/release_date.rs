/// Completes a `YYYY-MM` release date with the first day of its month and returns any other text
/// unchanged.
pub(crate) fn normalize(release_date: &str) -> String {
    if is_year_and_month(release_date) {
        format!("{release_date}-01")
    } else {
        release_date.to_owned()
    }
}

fn is_year_and_month(text: &str) -> bool {
    let Some((year, month)) = text.split_once('-') else {
        return false;
    };
    year.len() == 4
        && year.bytes().all(|byte| byte.is_ascii_digit())
        && month.len() == 2
        && month.bytes().all(|byte| byte.is_ascii_digit())
        && ("01"..="12").contains(&month)
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn only_a_year_and_valid_month_gain_the_first_day() {
        for (release_date, expected) in [
            ("2025-09", "2025-09-01"),
            ("2025-01", "2025-01-01"),
            ("2025-12", "2025-12-01"),
            ("", ""),
            ("2025-09-30", "2025-09-30"),
            ("2025-00", "2025-00"),
            ("2025-13", "2025-13"),
            ("2025-9", "2025-9"),
            ("2025-0a", "2025-0a"),
            ("25-09", "25-09"),
            ("20x5-09", "20x5-09"),
            ("2025", "2025"),
            ("soon", "soon"),
        ] {
            assert_eq!(normalize(release_date), expected, "{release_date}");
        }
    }
}
