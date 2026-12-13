use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub const HOUR_MS: i64 = 3_600_000;
pub const DAY_MS: i64 = 24 * HOUR_MS;
pub const WEEK_MS: i64 = 7 * DAY_MS;

#[derive(Serialize, Clone, Default)]
pub struct Session {
    pub used: u64,
    pub limit: u64,
    pub remaining: u64,
}

#[derive(Serialize, Clone, Default)]
pub struct General {
    pub used: u64,
}

#[derive(Serialize, Clone, Default)]
pub struct Details {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_create: u64,
}

#[derive(Serialize, Clone)]
pub struct Tool {
    pub id: &'static str,
    pub name: &'static str,
    pub installed: bool,
    pub has_data: bool,
    pub unit: &'static str,
    pub percent: Option<f64>,
    pub session: Session,
    pub general: General,
    pub details: Option<Details>,
}

impl Tool {
    pub fn not_installed(id: &'static str, name: &'static str, unit: &'static str) -> Self {
        Tool {
            id,
            name,
            installed: false,
            has_data: false,
            unit,
            percent: None,
            session: Session::default(),
            general: General::default(),
            details: None,
        }
    }

    pub fn build(
        id: &'static str,
        name: &'static str,
        unit: &'static str,
        used: u64,
        limit: u64,
        general: u64,
        details: Option<Details>,
        percent_override: Option<f64>,
    ) -> Self {
        let pct = percent_override.unwrap_or_else(|| {
            if limit == 0 {
                0.0
            } else {
                used as f64 * 100.0 / limit as f64
            }
        });
        Tool {
            id,
            name,
            installed: true,
            has_data: used > 0 || general > 0,
            unit,
            percent: Some(pct.clamp(0.0, 999.0).round()),
            session: Session {
                used,
                limit,
                remaining: limit.saturating_sub(used),
            },
            general: General { used: general },
            details,
        }
    }
}

#[derive(Serialize, Clone)]
pub struct Snapshot {
    pub updated_at: i64,
    pub tools: Vec<Tool>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    pub theme: String,
    pub lang: String,
    pub auto_refresh: bool,
    pub refresh_secs: u64,
    pub show_tokens: bool,
    pub claude_session_tokens: u64,
    pub gemini_daily_requests: u64,
    pub codex_session_tokens: u64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            theme: "system".into(),
            lang: "auto".into(),
            auto_refresh: true,
            refresh_secs: 30,
            show_tokens: false,
            claude_session_tokens: 500_000,
            gemini_daily_requests: 500,
            codex_session_tokens: 200_000,
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Settings {
    pub theme: String,
    pub lang: String,
    pub auto_refresh: bool,
    pub refresh_secs: u64,
    pub show_tokens: bool,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

pub fn mtime_ms(meta: &std::fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Parses `YYYY-MM-DDTHH:MM:SS[.fff]Z|±HH:MM` into epoch milliseconds.
pub fn parse_iso_ms(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let num = |a: usize, n: usize| -> Option<i64> { s.get(a..a + n)?.parse::<i64>().ok() };
    let (y, mo, d) = (num(0, 4)?, num(5, 2)?, num(8, 2)?);
    let (h, mi, sec) = (num(11, 2)?, num(14, 2)?, num(17, 2)?);
    let mut i = 19;
    let mut ms = 0;
    if b.get(i) == Some(&b'.') {
        let mut digits = 0;
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            if digits < 3 {
                ms = ms * 10 + (b[i] - b'0') as i64;
                digits += 1;
            }
            i += 1;
        }
        while digits < 3 {
            ms *= 10;
            digits += 1;
        }
    }
    let mut offset_min = 0;
    if let Some(&c) = b.get(i) {
        if c == b'+' || c == b'-' {
            let oh = num(i + 1, 2)?;
            let om = s.get(i + 4..i + 6).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
            offset_min = (oh * 60 + om) * if c == b'-' { -1 } else { 1 };
        }
    }
    // days_from_civil (Howard Hinnant)
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if mo > 2 { mo - 3 } else { mo + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 24 + h) * 60 + mi - offset_min) * 60_000 + sec * 1000 + ms)
}
