use chrono::{DateTime, Local, Utc};
use uuid::Uuid;

pub fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

pub fn new_id(prefix: &str) -> String {
    format!("{}_{}", prefix, Uuid::new_v4().simple())
}

pub fn to_iso_utc(ms: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(ms)
        .map(|dt| dt.to_rfc3339())
        .unwrap_or_else(|| DateTime::<Utc>::from_timestamp_millis(0).unwrap().to_rfc3339())
}

pub fn to_iso_local(ms: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(ms)
        .map(|dt| dt.with_timezone(&Local).to_rfc3339())
        .unwrap_or_else(|| to_iso_utc(ms))
}

pub fn hash_string(value: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(value.as_bytes());
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_prefixed() {
        let a = new_id("evt");
        let b = new_id("evt");
        assert_ne!(a, b);
        assert!(a.starts_with("evt_"));
    }

    #[test]
    fn iso_conversion_roundtrip() {
        let ms = 1_700_000_000_000i64;
        assert_eq!(to_iso_utc(ms), "2023-11-14T22:13:20+00:00");
        assert!(to_iso_local(ms).contains('+'));
    }
}
