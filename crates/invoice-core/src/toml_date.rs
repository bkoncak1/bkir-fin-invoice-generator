//! Serde helpers for TOML local dates (`date = 2026-11-09`).
//!
//! TOML has a native date type that does not deserialize into
//! `chrono::NaiveDate` directly; these helpers go through
//! `toml::value::Datetime` and also accept `"2026-11-09"` strings.

use chrono::NaiveDate;
use serde::Deserialize;
use serde::de::{self, Deserializer};

#[derive(Deserialize)]
#[serde(untagged)]
enum Raw {
    Toml(toml::value::Datetime),
    Text(String),
}

fn convert<E: de::Error>(raw: Raw) -> Result<NaiveDate, E> {
    match raw {
        Raw::Toml(dt) => {
            let d = dt
                .date
                .ok_or_else(|| E::custom("expected a date like 2026-11-09"))?;
            NaiveDate::from_ymd_opt(d.year.into(), d.month.into(), d.day.into())
                .ok_or_else(|| E::custom(format!("invalid date {dt}")))
        }
        Raw::Text(s) => NaiveDate::parse_from_str(&s, "%Y-%m-%d")
            .map_err(|_| E::custom(format!("invalid date {s:?}, expected YYYY-MM-DD"))),
    }
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<NaiveDate, D::Error> {
    convert(Raw::deserialize(d)?)
}

pub mod option {
    use super::*;

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<NaiveDate>, D::Error> {
        Option::<Raw>::deserialize(d)?.map(convert).transpose()
    }
}
