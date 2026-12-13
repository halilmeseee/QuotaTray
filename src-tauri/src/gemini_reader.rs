//! Read-only reader for `~/.gemini/antigravity-cli/conversations/*.db`.
//! Databases are opened read-only. A request is one user prompt step (step_type 14);
//! model response steps (15) and tool results (132) are agent-internal and not counted.
//! The timestamp comes from the step metadata protobuf (field 1, sub-field 1 = epoch secs).
//! Token fields in the blobs are undocumented, so only request counters are reported.

use crate::model::{home_dir, mtime_ms, Tool, DAY_MS, WEEK_MS};
use rusqlite::{Connection, OpenFlags};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

const USER_STEP_TYPE: i64 = 14;

struct DbCache {
    mtime: i64,
    len: u64,
    request_ts: Vec<i64>,
}

#[derive(Default)]
pub struct GeminiReader {
    dbs: HashMap<PathBuf, DbCache>,
}

fn root() -> Option<PathBuf> {
    home_dir().map(|h| h.join(".gemini").join("antigravity-cli"))
}

pub fn installed() -> bool {
    root().map(|p| p.exists()).unwrap_or(false)
}

impl GeminiReader {
    pub fn scan(&mut self, now: i64, daily_limit: u64) -> Tool {
        if !installed() {
            return Tool::not_installed("gemini", "Gemini CLI", "requests");
        }
        let mut seen: Vec<PathBuf> = Vec::new();
        if let Some(dir) = root().map(|r| r.join("conversations")) {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for f in rd.flatten() {
                    let path = f.path();
                    if path.extension().and_then(|e| e.to_str()) != Some("db") {
                        continue;
                    }
                    let Ok(meta) = f.metadata() else { continue };
                    let mtime = mtime_ms(&meta);
                    if mtime < now - WEEK_MS - DAY_MS {
                        continue;
                    }
                    let stale = self
                        .dbs
                        .get(&path)
                        .map(|c| c.mtime != mtime || c.len != meta.len())
                        .unwrap_or(true);
                    if stale {
                        let request_ts = read_requests(&path, mtime);
                        self.dbs.insert(path.clone(), DbCache { mtime, len: meta.len(), request_ts });
                    }
                    seen.push(path);
                }
            }
        }
        self.dbs.retain(|p, _| seen.contains(p));

        let (mut day, mut week) = (0u64, 0u64);
        for ts in self.dbs.values().flat_map(|c| c.request_ts.iter()) {
            if *ts >= now - WEEK_MS {
                week += 1;
            }
            if *ts >= now - DAY_MS {
                day += 1;
            }
        }
        Tool::build("gemini", "Gemini CLI", "requests", day, daily_limit, week, None, None)
    }
}

fn read_requests(path: &PathBuf, fallback_ts: i64) -> Vec<i64> {
    let Ok(conn) = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return Vec::new();
    };
    let _ = conn.busy_timeout(Duration::from_millis(250));
    let Ok(mut stmt) = conn.prepare("SELECT metadata FROM steps WHERE step_type = ?1") else {
        return Vec::new();
    };
    let Ok(rows) = stmt.query_map([USER_STEP_TYPE], |r| r.get::<_, Option<Vec<u8>>>(0)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for blob in rows.flatten().flatten() {
        if let Some(secs) = step_timestamp(&blob) {
            out.push(secs * 1000);
        }
    }
    if out.is_empty() {
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM steps WHERE step_type = ?1", [USER_STEP_TYPE], |r| r.get(0))
            .unwrap_or(0);
        out = vec![fallback_ts; n as usize];
    }
    out
}

fn varint(b: &[u8], p: &mut usize) -> Option<u64> {
    let (mut r, mut shift) = (0u64, 0);
    loop {
        let c = *b.get(*p)?;
        *p += 1;
        r |= ((c & 0x7f) as u64) << shift;
        if c & 0x80 == 0 {
            return Some(r);
        }
        shift += 7;
        if shift > 63 {
            return None;
        }
    }
}

/// Top-level protobuf walk: field 1 = timestamp message (sub-field 1 = epoch secs).
fn step_timestamp(b: &[u8]) -> Option<i64> {
    let mut p = 0usize;
    while p < b.len() {
        let tag = varint(b, &mut p)?;
        let (field, wire) = (tag >> 3, tag & 7);
        match wire {
            0 => {
                varint(b, &mut p)?;
            }
            1 => p += 8,
            5 => p += 4,
            2 => {
                let len = varint(b, &mut p)? as usize;
                let end = p.checked_add(len).filter(|e| *e <= b.len())?;
                if field == 1 {
                    return first_varint_field(&b[p..end], 1).map(|s| s as i64);
                }
                p = end;
            }
            _ => return None,
        }
    }
    None
}

fn first_varint_field(b: &[u8], want: u64) -> Option<u64> {
    let mut p = 0usize;
    while p < b.len() {
        let tag = varint(b, &mut p)?;
        let (field, wire) = (tag >> 3, tag & 7);
        match wire {
            0 => {
                let v = varint(b, &mut p)?;
                if field == want {
                    return Some(v);
                }
            }
            1 => p += 8,
            5 => p += 4,
            2 => {
                let len = varint(b, &mut p)? as usize;
                p = p.checked_add(len)?;
            }
            _ => return None,
        }
    }
    None
}
