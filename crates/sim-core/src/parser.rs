//! Input XLSX/CSV parsing and non-destructive validation.

use std::collections::HashSet;
use std::io::Cursor;

use calamine::{open_workbook_auto_from_rs, Data, Reader};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use thiserror::Error;

use crate::models::{
    ColumnMapping, ConsumptionRecord, DetectedColumns, ValidationIssue, ValidationReport,
    ValidationSeverity, INTERVALS_PER_YEAR,
};

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("Unsupported or unreadable file format: {0}")]
    InvalidFormat(String),
    #[error("No worksheet or rows found in file")]
    EmptyFile,
    #[error("Missing required column: {0}")]
    MissingColumn(String),
}

#[derive(Debug, Clone)]
pub struct ParsedTable {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// Loads raw string table from CSV bytes without mutating any values.
pub fn read_csv_table(bytes: &[u8]) -> Result<ParsedTable, ParseError> {
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(bytes);
    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| ParseError::InvalidFormat(e.to_string()))?
        .iter()
        .map(|h| h.trim().to_string())
        .collect();
    if headers.is_empty() {
        return Err(ParseError::EmptyFile);
    }
    let mut rows = Vec::new();
    for rec in rdr.records() {
        let rec = rec.map_err(|e| ParseError::InvalidFormat(e.to_string()))?;
        rows.push(rec.iter().map(|c| c.trim().to_string()).collect());
    }
    if rows.is_empty() {
        return Err(ParseError::EmptyFile);
    }
    Ok(ParsedTable { headers, rows })
}

/// Loads raw string table from XLSX/XLS bytes (first worksheet or specified sheet).
pub fn read_xlsx_table(bytes: &[u8], sheet_name: Option<&str>) -> Result<ParsedTable, ParseError> {
    let cursor = Cursor::new(bytes);
    let mut wb = open_workbook_auto_from_rs(cursor)
        .map_err(|e| ParseError::InvalidFormat(e.to_string()))?;
    let target_sheet = match sheet_name {
        Some(name) => name.to_string(),
        None => wb
            .sheet_names()
            .first()
            .cloned()
            .ok_or(ParseError::EmptyFile)?,
    };
    let range = wb
        .worksheet_range(&target_sheet)
        .map_err(|e| ParseError::InvalidFormat(e.to_string()))?;
    let mut iter = range.rows();
    let header_row = iter.next().ok_or(ParseError::EmptyFile)?;
    let headers: Vec<String> = header_row.iter().map(cell_to_string).collect();
    let mut rows = Vec::new();
    for r in iter {
        if r.iter().all(|c| matches!(c, Data::Empty)) {
            continue;
        }
        rows.push(r.iter().map(cell_to_string).collect());
    }
    if rows.is_empty() {
        return Err(ParseError::EmptyFile);
    }
    Ok(ParsedTable { headers, rows })
}

fn cell_to_string(cell: &Data) -> String {
    match cell {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Float(f) => f.to_string(),
        Data::Int(i) => i.to_string(),
        Data::Bool(b) => b.to_string(),
        Data::DateTime(dt) => dt.as_f64().to_string(),
        Data::DateTimeIso(s) => s.trim().to_string(),
        Data::DurationIso(s) => s.trim().to_string(),
        Data::Error(e) => format!("#ERR:{e:?}"),
    }
}

/// Auto-detects timestamp and consumption column candidates.
pub fn detect_columns(table: &ParsedTable) -> DetectedColumns {
    let mut timestamp_candidates = Vec::new();
    let mut consumption_candidates = Vec::new();

    for (idx, h) in table.headers.iter().enumerate() {
        let lower = h.trim().to_ascii_lowercase();
        if lower == "consumption"
            || lower.contains("consumption")
            || lower.contains("kwh")
            || lower.contains("load")
        {
            consumption_candidates.push(h.clone());
        }
        let ts_header_match = lower == "timestamp"
            || lower == "time stamp"
            || lower == "datetime"
            || lower == "date"
            || lower.contains("timestamp")
            || lower.contains("time stamp");
        let sample_is_ts = table
            .rows
            .iter()
            .take(5)
            .filter_map(|r| r.get(idx))
            .any(|v| parse_timestamp(v).is_ok());

        if ts_header_match || (sample_is_ts && !consumption_candidates.contains(h)) {
            timestamp_candidates.push(h.clone());
        }
    }

    // Prioritize exact "consumption" first if present.
    consumption_candidates.sort_by_key(|h| {
        let l = h.trim().to_ascii_lowercase();
        if l == "consumption" {
            0
        } else if l.contains("gross consumption") {
            1
        } else {
            2
        }
    });

    DetectedColumns {
        headers: table.headers.clone(),
        timestamp_candidates,
        consumption_candidates,
    }
}

/// Parses and validates customer consumption rows without mutating source values.
pub fn parse_and_validate(
    table: &ParsedTable,
    mapping: &ColumnMapping,
    filename: &str,
) -> Result<(Vec<ConsumptionRecord>, ValidationReport), ParseError> {
    let ts_idx = table
        .headers
        .iter()
        .position(|h| h == &mapping.timestamp_col)
        .ok_or_else(|| ParseError::MissingColumn(mapping.timestamp_col.clone()))?;
    let cons_idx = table
        .headers
        .iter()
        .position(|h| h == &mapping.consumption_col)
        .ok_or_else(|| ParseError::MissingColumn(mapping.consumption_col.clone()))?;
    let time_idx = match &mapping.time_col {
        Some(col) => Some(
            table
                .headers
                .iter()
                .position(|h| h == col)
                .ok_or_else(|| ParseError::MissingColumn(col.clone()))?,
        ),
        None => None,
    };

    let mut records = Vec::with_capacity(table.rows.len());
    let mut issues = Vec::new();
    let mut seen_timestamps: HashSet<NaiveDateTime> = HashSet::with_capacity(table.rows.len());

    for (row_idx, row) in table.rows.iter().enumerate() {
        let ts_raw = row.get(ts_idx).map(String::as_str).unwrap_or("").trim();
        let time_raw = time_idx
            .and_then(|i| row.get(i))
            .map(String::as_str)
            .unwrap_or("")
            .trim();
        let cons_raw = row.get(cons_idx).map(String::as_str).unwrap_or("").trim();

        let combined_ts_raw = if time_raw.is_empty() {
            ts_raw.to_string()
        } else {
            format!("{ts_raw} {time_raw}")
        };

        let parsed_ts = if ts_raw.is_empty() {
            issues.push(ValidationIssue {
                severity: ValidationSeverity::Error,
                row_index: Some(row_idx),
                code: "MISSING_TIMESTAMP".to_string(),
                message: format!("Row {} has empty timestamp", row_idx + 1),
            });
            None
        } else {
            match parse_timestamp_with_optional_time(ts_raw, time_raw) {
                Ok(dt) => {
                    if !seen_timestamps.insert(dt) {
                        issues.push(ValidationIssue {
                            severity: ValidationSeverity::Error,
                            row_index: Some(row_idx),
                            code: "DUPLICATE_TIMESTAMP".to_string(),
                            message: format!(
                                "Duplicate timestamp '{}' at row {}",
                                combined_ts_raw,
                                row_idx + 1
                            ),
                        });
                    }
                    Some(dt)
                }
                Err(_) => {
                    issues.push(ValidationIssue {
                        severity: ValidationSeverity::Error,
                        row_index: Some(row_idx),
                        code: "INVALID_TIMESTAMP".to_string(),
                        message: format!(
                            "Unrecognized timestamp '{}' at row {}",
                            combined_ts_raw,
                            row_idx + 1
                        ),
                    });
                    None
                }
            }
        };

        let parsed_cons = match cons_raw.replace(',', "").parse::<f64>() {
            Ok(val) if val.is_finite() => {
                if val < 0.0 {
                    issues.push(ValidationIssue {
                        severity: ValidationSeverity::Warning,
                        row_index: Some(row_idx),
                        code: "NEGATIVE_CONSUMPTION".to_string(),
                        message: format!(
                            "Negative consumption ({val}) at row {} (preserved as-is)",
                            row_idx + 1
                        ),
                    });
                }
                Some(val)
            }
            _ => {
                issues.push(ValidationIssue {
                    severity: ValidationSeverity::Error,
                    row_index: Some(row_idx),
                    code: "NON_NUMERIC_CONSUMPTION".to_string(),
                    message: format!(
                        "Non-numeric consumption '{}' at row {}",
                        cons_raw,
                        row_idx + 1
                    ),
                });
                None
            }
        };

        if let (Some(ts), Some(cons)) = (parsed_ts, parsed_cons) {
            let slot_idx = timestamp_to_slot_idx(ts, time_raw);
            let is_sunday = ts.weekday() == chrono::Weekday::Sun;
            records.push(ConsumptionRecord {
                row_index: row_idx,
                timestamp_raw: combined_ts_raw,
                timestamp: ts,
                slot_idx,
                is_sunday,
                consumption_kwh: cons,
            });
        }
    }

    // Check interval regularity & missing intervals without modifying source data.
    for pair in records.windows(2) {
        let diff_mins = (pair[1].timestamp - pair[0].timestamp).num_minutes();
        if diff_mins != 30 {
            let code = if diff_mins > 30 {
                "MISSING_INTERVAL"
            } else {
                "IRREGULAR_INTERVAL"
            };
            issues.push(ValidationIssue {
                severity: ValidationSeverity::Warning,
                row_index: Some(pair[1].row_index),
                code: code.to_string(),
                message: format!(
                    "Interval between row {} and {} is {} minutes (expected 30)",
                    pair[0].row_index + 1,
                    pair[1].row_index + 1,
                    diff_mins
                ),
            });
        }
    }

    if table.rows.len() != INTERVALS_PER_YEAR {
        issues.push(ValidationIssue {
            severity: ValidationSeverity::Warning,
            row_index: None,
            code: "UNEXPECTED_ROW_COUNT".to_string(),
            message: format!(
                "Expected {INTERVALS_PER_YEAR} half-hour intervals, found {}",
                table.rows.len()
            ),
        });
    }

    if records
        .iter()
        .any(|r| r.timestamp.month() == 2 && r.timestamp.day() == 29)
    {
        issues.push(ValidationIssue {
            severity: ValidationSeverity::Warning,
            row_index: None,
            code: "LEAP_YEAR_FEB29".to_string(),
            message: "File contains Feb 29 (leap year); standard VWEM series has 17,520 intervals"
                .to_string(),
        });
    }

    let is_blocking = issues
        .iter()
        .any(|i| i.severity == ValidationSeverity::Error);

    let report = ValidationReport {
        filename: filename.to_string(),
        row_count: table.rows.len(),
        issues,
        is_blocking,
    };

    Ok((records, report))
}

fn timestamp_to_slot_idx(ts: NaiveDateTime, time_raw: &str) -> usize {
    let t = time_raw.trim();
    if !t.is_empty() {
        if t == "24:00" {
            return 47;
        }
        if let Ok(nt) = NaiveTime::parse_from_str(t, "%H:%M")
            .or_else(|_| NaiveTime::parse_from_str(t, "%H:%M:%S"))
        {
            // Workbook slots: 00:30 -> 0, 01:00 -> 1, ..., 23:30 -> 46, 24:00 -> 47.
            let raw = (nt.hour() as usize) * 2 + (nt.minute() as usize) / 30;
            return (raw + 47) % 48;
        }
    }
    let raw_slot = (ts.hour() as usize) * 2 + (ts.minute() as usize) / 30;
    raw_slot.min(47)
}

pub fn parse_timestamp(s: &str) -> Result<NaiveDateTime, ()> {
    let s = s.trim();
    if s.is_empty() {
        return Err(());
    }
    // Try Excel serial number (days since 1899-12-30)
    if let Ok(serial) = s.parse::<f64>() {
        if serial.is_finite() && serial > 10_000.0 && serial < 100_000.0 {
            let base = NaiveDate::from_ymd_opt(1899, 12, 30)
                .unwrap()
                .and_hms_opt(0, 0, 0)
                .unwrap();
            let total_secs = (serial * 86_400.0).round() as i64;
            return Ok(base + Duration::seconds(total_secs));
        }
    }

    let dt_formats = [
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%dT%H:%M",
        "%d/%m/%Y %H:%M:%S",
        "%d/%m/%Y %H:%M",
        "%m/%d/%Y %H:%M:%S",
        "%m/%d/%Y %H:%M",
        "%Y/%m/%d %H:%M:%S",
        "%Y/%m/%d %H:%M",
    ];
    for fmt in dt_formats {
        if let Ok(dt) = NaiveDateTime::parse_from_str(s, fmt) {
            return Ok(dt);
        }
    }

    let d_formats = ["%Y-%m-%d", "%d/%m/%Y", "%m/%d/%Y"];
    for fmt in d_formats {
        if let Ok(d) = NaiveDate::parse_from_str(s, fmt) {
            return Ok(d.and_hms_opt(0, 0, 0).unwrap());
        }
    }

    Err(())
}

fn parse_timestamp_with_optional_time(ts_raw: &str, time_raw: &str) -> Result<NaiveDateTime, ()> {
    if time_raw.is_empty() {
        return parse_timestamp(ts_raw);
    }
    if time_raw == "24:00" {
        let base = parse_timestamp(ts_raw)?.date().and_hms_opt(0, 0, 0).unwrap();
        return Ok(base + Duration::hours(24));
    }
    if let Ok(t) = NaiveTime::parse_from_str(time_raw, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(time_raw, "%H:%M:%S"))
    {
        let d = parse_timestamp(ts_raw)?.date();
        return Ok(d.and_time(t));
    }
    parse_timestamp(&format!("{ts_raw} {time_raw}"))
}
