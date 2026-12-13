//! Read-only reader for `~/.codex/sessions/**/*.jsonl`.
//! Each session file carries cumulative `token_count` events; the last one holds
//! the session total and, when present, the rate-limit percentage.

use crate::model::{home_dir, mtime_ms, parse_iso_ms, Details, Tool, DAY_MS, WEEK_MS};
use memchr::memmem;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const TAIL_BYTES: u64 = 512 * 1024;

#[derive(Deserialize)]
struct Line {
    timestamp: Option<String>,
    payload: Option<Payload>,
}

#[derive(Deserialize)]
struct Payload {
    info: Option<Info>,
    rate_limits: Option<Rate>,
}

#[derive(Deserialize)]
struct Info {
    total_token_usage: Option<Tok>,
}

#[derive(Deserialize)]
struct Tok {
    input_tokens: Option<u64>,
    cached_input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    total_tokens: Option<u64>,
}

#[derive(Deserialize)]
struct Rate {
    primary: Option<Limit>,
}

#[derive(Deserialize)]
struct Limit {
    used_percent: Option<f64>,
    window_minutes: Option<u64>,
}

#[derive(Clone)]
struct SessionTotals {
    ts: i64,
    total: u64,
    input: u64,
    output: u64,
    cached: u64,
    rate_percent: Option<(f64, i64)>, // (percent, window_ms)
}

struct FileCache {
    mtime: i64,
    len: u64,
    totals: Option<SessionTotals>,
}

#[derive(Default)]
pub struct CodexReader {
    files: HashMap<PathBuf, FileCache>,
}

fn root() -> Option<PathBuf> {
    home_dir().map(|h| h.join(".codex"))
}

pub fn installed() -> bool {
    root().map(|p| p.exists()).unwrap_or(false)
}

impl CodexReader {
    pub fn scan(&mut self, now: i64, session_limit: u64) -> Tool {
        if !installed() {
            return Tool::not_installed("codex", "Codex CLI", "tokens");
        }
        let mut found = Vec::new();
        if let Some(r) = root() {
            collect_jsonl(&r.join("sessions"), 0, &mut found);
        }
        let mut seen: Vec<PathBuf> = Vec::new();
        for (path, mtime, len) in found {
            if mtime < now - WEEK_MS - DAY_MS {
                continue;
            }
            let stale = self
                .files
                .get(&path)
                .map(|c| c.mtime != mtime || c.len != len)
                .unwrap_or(true);
            if stale {
                let totals = read_totals(&path, len, mtime);
                self.files.insert(path.clone(), FileCache { mtime, len, totals });
            }
            seen.push(path);
        }
        self.files.retain(|p, _| seen.contains(p));

        let mut general = 0u64;
        let mut latest: Option<&SessionTotals> = None;
        for t in self.files.values().filter_map(|c| c.totals.as_ref()) {
            if t.ts >= now - WEEK_MS {
                general += t.total;
            }
            if latest.map(|l| t.ts > l.ts).unwrap_or(true) {
                latest = Some(t);
            }
        }
        let Some(s) = latest else {
            return Tool::build("codex", "Codex CLI", "tokens", 0, session_limit, 0, Some(Details::default()), None);
        };
        let percent = s
            .rate_percent
            .filter(|(_, window_ms)| now - s.ts < *window_ms)
            .map(|(p, _)| p);
        let details = Details {
            input: s.input.saturating_sub(s.cached),
            output: s.output,
            cache_read: s.cached,
            cache_create: 0,
        };
        Tool::build("codex", "Codex CLI", "tokens", s.total, session_limit, general, Some(details), percent)
    }
}

fn collect_jsonl(dir: &Path, depth: u8, out: &mut Vec<(PathBuf, i64, u64)>) {
    if depth > 5 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let path = e.path();
        let Ok(meta) = e.metadata() else { continue };
        if meta.is_dir() {
            collect_jsonl(&path, depth + 1, out);
        } else if path.extension().and_then(|x| x.to_str()) == Some("jsonl") {
            out.push((path, mtime_ms(&meta), meta.len()));
        }
    }
}

fn read_totals(path: &Path, len: u64, mtime: i64) -> Option<SessionTotals> {
    let mut f = File::open(path).ok()?;
    let start = len.saturating_sub(TAIL_BYTES);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::with_capacity((len - start) as usize);
    f.read_to_end(&mut buf).ok()?;
    let body: &[u8] = if start > 0 {
        let nl = memchr::memchr(b'\n', &buf)?;
        &buf[nl + 1..]
    } else {
        &buf
    };
    let finder = memmem::Finder::new(b"\"token_count\"");
    let mut best: Option<SessionTotals> = None;
    for raw in body.split(|b| *b == b'\n') {
        if finder.find(raw).is_none() {
            continue;
        }
        let Ok(line) = serde_json::from_slice::<Line>(raw) else { continue };
        let Some(p) = line.payload else { continue };
        let Some(t) = p.info.and_then(|i| i.total_token_usage) else { continue };
        let (input, output) = (t.input_tokens.unwrap_or(0), t.output_tokens.unwrap_or(0));
        let ts = line.timestamp.as_deref().and_then(parse_iso_ms).unwrap_or(mtime);
        let rate_percent = p
            .rate_limits
            .and_then(|r| r.primary)
            .and_then(|l| Some((l.used_percent?, l.window_minutes.unwrap_or(300) as i64 * 60_000)));
        best = Some(SessionTotals {
            ts,
            total: t.total_tokens.unwrap_or(input + output),
            input,
            output,
            cached: t.cached_input_tokens.unwrap_or(0),
            rate_percent,
        });
    }
    best
}
