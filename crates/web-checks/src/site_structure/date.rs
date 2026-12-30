/// Ein Kalenderdatum (proleptisch gregorianisch), genug für `lastmod`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Date {
    /// Ein gültiges Datum, sonst `None`.
    pub fn new(year: i32, month: u32, day: u32) -> Option<Self> {
        let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return None,
        };
        (1..=days)
            .contains(&day)
            .then_some(Self { year, month, day })
    }

    /// Liest das Datum eines Werts im W3C-Datumsformat, wie es das
    /// Sitemap-Protokoll für `lastmod` verlangt: `JJJJ-MM-TT`, optional mit
    /// Uhrzeit (`2026-12-02T14:15:40+00:00`). Die Uhrzeit muss wohlgeformt sein,
    /// die Zeitzone darf fehlen; beide zählen nicht mit, es zählt das Datum, wie es geschrieben steht. Nur
    /// Jahr (`2026`) oder Jahr und Monat (`2026-12`) sind nach W3C zulässig,
    /// sagen aber keinen Tag und gelten hier als unlesbar.
    pub fn parse_w3c(value: &str) -> Option<Self> {
        let v = value.trim();
        let date = v.get(..10)?;
        match v.get(10..)? {
            "" => {}
            rest if rest.strip_prefix('T').is_some_and(is_w3c_time) => {}
            _ => return None,
        }
        let b = date.as_bytes();
        if b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let digits = |s: &str| {
            s.bytes()
                .all(|c| c.is_ascii_digit())
                .then(|| s.parse().ok())?
        };
        Self::new(
            digits(&date[..4])?,
            digits(&date[5..7])? as u32,
            digits(&date[8..])? as u32,
        )
    }

    /// Tage seit 1970-01-01 (Algorithmus `days_from_civil`, H. Hinnant).
    fn days(self) -> i64 {
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = i64::from(self.month);
        let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// Tage von `self` bis `later`; negativ, wenn `later` früher liegt.
    pub fn days_until(self, later: Date) -> i64 {
        later.days() - self.days()
    }
}

/// `hh:mm[:ss[.s]]`, danach optional `Z` oder `±hh:mm`.
fn is_w3c_time(value: &str) -> bool {
    let (time, zone) = match value.find(['Z', '+', '-']) {
        Some(i) => value.split_at(i),
        None => (value, ""),
    };
    let below = |s: &str, limit: u8| {
        s.len() == 2
            && s.bytes().all(|b| b.is_ascii_digit())
            && s.parse::<u8>().is_ok_and(|n| n < limit)
    };
    let mut parts = time.splitn(3, ':');
    let hour = parts.next().is_some_and(|h| below(h, 24));
    let minute = parts.next().is_some_and(|m| below(m, 60));
    let second = parts.next().is_none_or(|s| {
        let (whole, fraction) = match s.split_once('.') {
            Some((whole, fraction)) => (whole, Some(fraction)),
            None => (s, None),
        };
        // 60 ist die Schaltsekunde.
        below(whole, 61)
            && fraction.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
    });
    let zone_ok = matches!(zone, "" | "Z")
        || zone
            .get(1..)
            .and_then(|z| z.split_once(':'))
            .is_some_and(|(h, m)| below(h, 24) && below(m, 60));
    hour && minute && second && zone_ok
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// Für jedes Datum, das `parse_w3c` liefern kann (Jahre 0 bis 9999): Der
    /// Folgetag hat die nächste Tageszahl. Damit zählt `days_until` jeden Tag
    /// genau einmal, auch über Schaltjahre und Jahrhunderte.
    #[kani::proof]
    fn der_folgetag_hat_die_naechste_tageszahl() {
        let heute = Date::new(
            kani::any_where(|j| (0..=9999).contains(j)),
            kani::any(),
            kani::any(),
        );
        kani::assume(heute.is_some());
        let heute = heute.unwrap();
        let morgen = Date::new(heute.year, heute.month, heute.day + 1)
            .or(Date::new(heute.year, heute.month + 1, 1))
            .or(Date::new(heute.year + 1, 1, 1))
            .unwrap();
        assert_eq!(heute.days_until(morgen), 1);
    }
}

#[cfg(test)]
mod tests {
    use super::Date;

    #[test]
    fn parses_w3c_forms() {
        let d = Date::new(2026, 12, 2).unwrap();
        assert_eq!(Date::parse_w3c("2026-12-02"), Some(d));
        assert_eq!(Date::parse_w3c(" 2026-12-02T14:15:40+00:00 "), Some(d));
        assert_eq!(Date::parse_w3c("2026-12-02T14:15Z"), Some(d));
        for bad in [
            "2026",
            "2026-12",
            "2026-13-01",
            "2026-02-30",
            "02.12.2026",
            "2026-12-02x",
            "2026/12/02",
            "2026-12-02T Müll",
            "2026-12-02T",
            "2026-12-02T25:00Z",
            "2026-12-02T14:15:40+0",
            "",
        ] {
            assert_eq!(Date::parse_w3c(bad), None, "{bad}");
        }
        assert!(Date::parse_w3c("2024-02-29").is_some());
        assert!(Date::parse_w3c("2100-02-29").is_none());
    }

    #[test]
    fn day_difference() {
        let a = Date::new(1970, 1, 1).unwrap();
        assert_eq!(a.days(), 0);
        assert_eq!(a.days_until(Date::new(2000, 3, 1).unwrap()), 11_017);
        let x = Date::new(2025, 12, 2).unwrap();
        let y = Date::new(2026, 12, 2).unwrap();
        assert_eq!(x.days_until(y), 365);
        assert_eq!(y.days_until(x), -365);
    }
}
