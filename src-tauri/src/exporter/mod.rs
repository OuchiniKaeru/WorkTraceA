use crate::database::Database;
use crate::error::{AppResult, AppError};
use crate::models::EventQuery;
use crate::repository::{EventRow, EVENT_COLUMNS};
use futures::StreamExt;
use std::io::Write;

pub async fn export_events(
    db: &Database,
    format: &str,
    query: &EventQuery,
    output_path: &str,
) -> AppResult<usize> {
    let limit = query.limit.unwrap_or(100_000).clamp(1, 1_000_000);
    let sql = format!(
        "SELECT {EVENT_COLUMNS} FROM events WHERE 1=1 \
         AND (?1 IS NULL OR timestamp >= ?1) \
         AND (?2 IS NULL OR timestamp <= ?2) \
         AND (?3 IS NULL OR event_type = ?3) \
         AND (?4 IS NULL OR session_id = ?4) \
         ORDER BY timestamp ASC LIMIT ?5"
    );
    let from_ms = parse_date_bound(query.date_from.as_deref(), true)?;
    let to_ms = parse_date_bound(query.date_to.as_deref(), false)?;
    let mut rows = sqlx::query_as::<_, EventRow>(&sql)
        .bind(from_ms)
        .bind(to_ms)
        .bind(query.event_type.as_deref())
        .bind(query.session_id.as_deref())
        .bind(limit)
        .fetch(db.pool());

    let mut file = std::fs::File::create(output_path)?;
    let mut count = 0usize;
    match format.to_lowercase().as_str() {
        "json" => write!(file, "[")?,
        "csv" => writeln!(file, "event_id,timestamp,event_type,source,session_id,application,target,attributes")?,
        "jsonl" => {}
        other => return Err(AppError::Validation(format!("unsupported export format: {other}"))),
    }
    while let Some(row) = rows.next().await {
        let event = row?.into_event()?;
        match format.to_lowercase().as_str() {
            "json" => {
                if count > 0 { write!(file, ",")?; }
                write!(file, "{}", serde_json::to_string(&event)?)?;
            }
            "jsonl" => writeln!(file, "{}", serde_json::to_string(&event)?)?,
            "csv" => {
                let app = event.application.as_ref().map(|a| a.name.as_str()).unwrap_or("");
                let target = event.target.as_ref().and_then(|t| t.path.as_deref()).unwrap_or("");
                writeln!(
                    file,
                    "{},{},{},{},{},{},{},{}",
                    csv_escape(&event.event_id),
                    event.timestamp_iso,
                    csv_escape(&event.event_type),
                    csv_escape(&event.source),
                    csv_escape(&event.session_id),
                    csv_escape(app),
                    csv_escape(target),
                    csv_escape(&event.attributes.to_string()),
                )?;
            }
            _ => unreachable!(),
        }
        count += 1;
    }
    if format.eq_ignore_ascii_case("json") { write!(file, "]")?; }
    file.flush()?;
    Ok(count)
}

fn parse_date_bound(value: Option<&str>, start: bool) -> AppResult<Option<i64>> {
    match value {
        None => Ok(None),
        Some(date) => {
            let date = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").map_err(|_| {
                AppError::Validation(format!("invalid date: {date} (expected YYYY-MM-DD)"))
            })?;
            let datetime = if start { date.and_hms_opt(0, 0, 0) } else { date.and_hms_opt(23, 59, 59) };
            let millis = datetime
                .ok_or_else(|| AppError::Validation("invalid date".into()))?
                .and_utc()
                .timestamp_millis();
            Ok(Some(millis))
        }
    }
}

fn csv_escape(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}
