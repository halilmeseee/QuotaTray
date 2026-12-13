//! Read-only reader for `~/.claude/projects/*/*.jsonl`.
//! Only lines containing `"usage"` are parsed; message text is never stored.

use crate::model::{home_dir, mtime_ms, parse_iso_ms, Details, Tool, DAY_MS, HOUR_MS, WEEK_MS};
use memchr::memmem;
use serde::Deserialize;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const SESSION_MS: i64 = 5 * HOUR_MS;
const KEEP_MS: i64 = WEEK_MS + DAY_MS;

#[derive(Deserialize)]
struct Line {
    timestamp: Option<String>,
    #[serde(rename = "requestId")]
    request_id: Option<String>,
    message: Option<Msg>,
}

#[derive(Deserialize)]
struct Msg {
    id: Option<String>,
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Usage {
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
}

#[derive(Clone, Copy)]
struct Entry {
    ts: i64,
    input: u64,
    output: u64,
    cache_read: u64,
    cache_create: u64,
}

impl Entry {
    fn billed(&self) -> u64 {
        self.input + self.output + self.cache_create
    }
}

struct FileCache {
    len: u64,
    offset: u64,
    entries: Vec<(u64, Entry)>,
}

#[derive(Default)]
pub struct ClaudeReader {
    files: HashMap<PathBuf, FileCache>,
}

pub fn installed() -> bool {
    root().map(|p| p.exists()).unwrap_or(false)
}

fn root() -> Option<PathBuf> {
    home_dir().map(|h| h.join(".claude").join("projects"))
}

fn hash_key(parts: &[&str]) -> u64 {
    let mut h = DefaultHasher::new();
    for p in parts {
        p.hash(&mut h);
    }
    h.finish()
}

impl ClaudeReader {
    pub fn scan(&mut self, now: i64, session_limit: u64) -> Tool {
        if !installed() {
            return Tool::not_installed("claude", "Claude Code", "tokens");
        }
        self.refresh_files(now);
        let mut merged: HashMap<u64, Entry> = HashMap::new();
        for fc in self.files.values() {
            for (key, e) in &fc.entries {
                merged
                    .entry(*key)
                    .and_modify(|old| {
                        if e.output >= old.output {
                            *old = *e;
                        }
                    })
                    .or_insert(*e);
            }
        }
        let mut entries: Vec<Entry> = merged.into_values().filter(|e| e.ts >= now - KEEP_MS).collect();
        entries.sort_by_key(|e| e.ts);

        let general: u64 = entries
            .iter()
            .filter(|e| e.ts >= now - WEEK_MS)
            .map(Entry::billed)
            .sum();

        let mut details = Details::default();
        let mut used = 0;
        if let Some(block) = active_block(&entries, now) {
            for e in block {
                used += e.billed();
                details.input += e.input;
                details.output += e.output;
                details.cache_read += e.cache_read;
                details.cache_create += e.cache_create;
            }
        }
        Tool::build("claude", "Claude Code", "tokens", used, session_limit, general, Some(details), None)
    }

    fn refresh_files(&mut self, now: i64) {
        let mut seen: Vec<PathBuf> = Vec::new();
        if let Some(root) = root() {
            if let Ok(projects) = std::fs::read_dir(&root) {
                for proj in projects.flatten() {
                    let Ok(files) = std::fs::read_dir(proj.path()) else { continue };
                    for f in files.flatten() {
                        let path = f.path();
                        if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
                            continue;
                        }
                        let Ok(meta) = f.metadata() else { continue };
                        if mtime_ms(&meta) < now - KEEP_MS {
                            continue;
                        }
                        self.update_file(&path, meta.len(), now);
                        seen.push(path);
                    }
                }
            }
        }
        self.files.retain(|p, _| seen.contains(p));
    }

    fn update_file(&mut self, path: &Path, len: u64, now: i64) {
        let fc = self.files.entry(path.to_path_buf()).or_insert(FileCache {
            len: 0,
            offset: 0,
            entries: Vec::new(),
        });
        if len == fc.len {
            return;
        }
        if len < fc.len {
            fc.offset = 0;
            fc.entries.clear();
        }
        fc.len = len;
        let Ok(mut file) = File::open(path) else { return };
        if file.seek(SeekFrom::Start(fc.offset)).is_err() {
            return;
        }
        let mut reader = BufReader::with_capacity(256 * 1024, file);
        let finder = memmem::Finder::new(b"\"usage\"");
        let path_str = path.to_string_lossy();
        let mut buf: Vec<u8> = Vec::new();
        loop {
            buf.clear();
            let Ok(n) = reader.read_until(b'\n', &mut buf) else { break };
            if n == 0 {
                break;
            }
            if buf.last() != Some(&b'\n') {
                break; // partial line still being written; re-read next time
            }
            let line_offset = fc.offset;
            fc.offset += n as u64;
            if finder.find(&buf).is_none() {
                continue;
            }
            let Ok(line) = serde_json::from_slice::<Line>(&buf) else { continue };
            let Some(msg) = line.message else { continue };
            let Some(u) = msg.usage else { continue };
            let Some(ts) = line.timestamp.as_deref().and_then(parse_iso_ms) else { continue };
            if ts < now - KEEP_MS {
                continue;
            }
            let key = match (&msg.id, &line.request_id) {
                (Some(m), r) => hash_key(&[m, r.as_deref().unwrap_or("")]),
                _ => hash_key(&[&path_str, &line_offset.to_string()]),
            };
            fc.entries.push((
                key,
                Entry {
                    ts,
                    input: u.input_tokens.unwrap_or(0),
                    output: u.output_tokens.unwrap_or(0),
                    cache_read: u.cache_read_input_tokens.unwrap_or(0),
                    cache_create: u.cache_creation_input_tokens.unwrap_or(0),
                },
            ));
        }
    }
}

/// Rolling 5h billing block: starts at the hour of the first message, ends 5h later,
/// restarts after a gap longer than 5h. Returns the block that is still active.
fn active_block(entries: &[Entry], now: i64) -> Option<&[Entry]> {
    let mut start_idx = 0;
    let mut block_start = 0;
    let mut last_ts = 0;
    for (i, e) in entries.iter().enumerate() {
        let new_block = i == 0 || e.ts >= block_start + SESSION_MS || e.ts - last_ts >= SESSION_MS;
        if new_block {
            start_idx = i;
            block_start = e.ts - e.ts.rem_euclid(HOUR_MS);
        }
        last_ts = e.ts;
    }
    if entries.is_empty() || now >= block_start + SESSION_MS {
        return None;
    }
    Some(&entries[start_idx..])
}
