//! The open raised decisions of every mission, read from their logs without reading the logs again (`specs/138b` §21.2 item 5; slice A10-S3).
//!
//! `observe.state` is read often and every mission's log is on disk, so each log is read once and then only what was added to it. What is
//! kept is the log's own decision lines, never a second record that could disagree with it: a log that shrank, was replaced or was
//! written over is read again from its start.

use crate::decision_raised::{fold, Rec};
use delphi_core::event::EventEnvelope;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

const KINDS: [&str; 3] = ["decision.raised", "decision.resolved", "decision.snoozed"];

/// What one mission has open: its raised decisions not yet answered, and its decision events (a snooze is judged by them and the time).
#[derive(Debug, Default)]
pub struct Open {
    pub recs: Vec<Rec>,
    pub events: Vec<EventEnvelope>,
}

#[derive(Default)]
struct Held {
    segment: u32,
    /// The bytes of that segment read, up to the end of its last whole line.
    at: u64,
    len: u64,
    file: (u64, Option<SystemTime>),
    open: Arc<Open>,
}

#[derive(Default)]
pub struct RaisedIndex(Mutex<BTreeMap<String, Held>>, #[cfg(test)] std::sync::atomic::AtomicBool);

impl RaisedIndex {
    #[cfg(test)]
    pub(crate) fn break_reads(&self, on: bool) {
        self.1.store(on, std::sync::atomic::Ordering::SeqCst);
    }

    /// Each mission of `missions` (its id and folder) with a decision open, in the order of their ids. Reads files: not for an async thread.
    pub fn open(&self, missions: &[(String, PathBuf)]) -> Vec<(String, Arc<Open>)> {
        #[cfg(test)]
        assert!(!self.1.load(std::sync::atomic::Ordering::SeqCst), "a test made the read fail");
        let mut held = self.0.lock().unwrap_or_else(|e| e.into_inner());
        held.retain(|id, _| missions.iter().any(|(m, _)| m == id));
        let mut out = Vec::new();
        for (id, dir) in missions {
            let h = held.entry(id.clone()).or_default();
            h.refresh(&dir.join("events"));
            if !h.open.recs.is_empty() {
                out.push((id.clone(), h.open.clone()));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }
}

fn segment(dir: &Path, n: u32) -> PathBuf {
    dir.join(format!("{n:06}.jsonl"))
}

fn stamp(m: &std::fs::Metadata) -> (u64, Option<SystemTime>) {
    use std::os::unix::fs::MetadataExt;
    (m.ino(), m.modified().ok())
}

impl Held {
    fn refresh(&mut self, dir: &Path) {
        let meta = |n: u32| std::fs::metadata(segment(dir, n)).ok();
        let mut now = meta(self.segment.max(1));
        if now.is_none() {
            // The log is gone, or another took its place that has not come so far.
            *self = Held::default();
            now = meta(1);
        }
        let Some(now) = now else { return };
        let (len, file) = (now.len(), stamp(&now));
        let more = meta(self.segment.max(1) + 1).is_some();
        if self.segment > 0 && len == self.len && file == self.file && !more {
            return;
        }
        // Only added to: the same file, no shorter than what was read of it, and changed by growing.
        let grew = self.segment > 0 && file.0 == self.file.0 && len >= self.at && (len != self.len || file.1 == self.file.1);
        let mut events = if grew { self.open.events.clone() } else { Vec::new() };
        let before = events.len();
        if !grew {
            *self = Held { segment: 1, ..Default::default() };
        }
        loop {
            let Ok(mut f) = std::fs::File::open(segment(dir, self.segment)) else { break };
            if let Ok(m) = f.metadata() {
                (self.len, self.file) = (m.len(), stamp(&m));
            }
            if f.seek(SeekFrom::Start(self.at)).is_ok() {
                self.at += lines(BufReader::with_capacity(1 << 16, f), &mut events);
            }
            if meta(self.segment + 1).is_none() {
                break;
            }
            (self.segment, self.at) = (self.segment + 1, 0);
        }
        if !grew || events.len() != before {
            self.open = Arc::new(Open { recs: fold(&events).into_iter().filter(|r| r.resolved.is_none()).collect(), events });
        }
    }
}

/// The decision events of the whole lines of `r`, and how many bytes those lines are; an unterminated last line is left for the next read.
fn lines(mut r: impl BufRead, events: &mut Vec<EventEnvelope>) -> u64 {
    let (mut read, mut line) = (0u64, Vec::new());
    loop {
        line.clear();
        match r.read_until(b'\n', &mut line) {
            Ok(n) if n > 0 && line.ends_with(b"\n") => read += n as u64,
            _ => return read,
        }
        // The kind is written before the payload and a quote inside a value is escaped, so the first `"type":"` is the event's own.
        let kind = line.windows(TYPE.len()).position(|w| w == TYPE).map_or(&[][..], |i| &line[i + TYPE.len()..]);
        if !kind.starts_with(b"decision.") {
            continue;
        }
        let parsed = std::str::from_utf8(&line).ok().and_then(|l| delphi_core::event::parse_line(l.trim_end_matches('\n')).ok());
        events.extend(parsed.filter(|e| KINDS.contains(&e.kind.as_str())));
    }
}

const TYPE: &[u8] = b"\"type\":\"";

#[cfg(test)]
mod tests {
    use super::*;
    use delphi_core::log::{EventLog, LogOptions};
    use serde_json::json;

    fn raised(id: &str) -> EventEnvelope {
        EventEnvelope::new("m1", "decision.raised", json!({"id": id, "kind": "question", "title": id, "summary": "s", "choices": [{"id": "a", "label": "A"}, {"id": "b", "label": "B"}]}))
    }

    fn ids(ix: &RaisedIndex, dir: &Path) -> Vec<String> {
        ix.open(&[("m1".into(), dir.to_path_buf())]).iter().flat_map(|(_, o)| o.recs.iter().map(|r| r.id.clone())).collect()
    }

    /// The index says what a replay of the log says, after each thing that can happen to a log: lines added, a new segment, a torn last
    /// line and its repair, a log replaced by another, and a mission removed.
    #[test]
    fn it_follows_the_log_through_growth_rotation_repair_and_replacement() {
        let (t, ix) = (tempfile::tempdir().unwrap(), RaisedIndex::default());
        let dir = t.path().join("m1");
        assert!(ids(&ix, &dir).is_empty(), "no log yet");
        let small = || LogOptions { max_segment_bytes: 700 };
        let mut log = EventLog::open(&dir, small()).unwrap();
        log.append(raised("rd_001")).unwrap();
        assert_eq!(ids(&ix, &dir), ["rd_001"]);
        // Its words inside another event's text are no decision.
        log.append(EventEnvelope::new("m1", "task.note", json!({"text": "\"type\":\"decision.raised\""}))).unwrap();
        log.append(raised("rd_002")).unwrap();
        log.append(raised("rd_003")).unwrap();
        assert!(dir.join("events/000002.jsonl").exists(), "the log turned to a new segment");
        assert_eq!(ids(&ix, &dir), ["rd_001", "rd_002", "rd_003"]);
        log.append(EventEnvelope::new("m1", "decision.resolved", json!({"id": "rd_002", "choice_id": "a"}))).unwrap();
        assert_eq!(ids(&ix, &dir), ["rd_001", "rd_003"]);
        assert_eq!(ids(&ix, &dir), ["rd_001", "rd_003"], "read again with nothing added");
        drop(log);

        let last = std::fs::read_dir(dir.join("events")).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jsonl")).max().unwrap();
        let whole = std::fs::read(&last).unwrap();
        std::fs::write(&last, [&whole[..], b"{\"v\":1,\"type\":\"decision.raised\",\"payl"].concat()).unwrap();
        assert_eq!(ids(&ix, &dir), ["rd_001", "rd_003"], "a line half written is not read");
        let mut log = EventLog::open(&dir, small()).unwrap();
        log.append(raised("rd_004")).unwrap();
        assert_eq!(ids(&ix, &dir), ["rd_001", "rd_003", "rd_004"]);
        let replayed: Vec<String> = fold(&delphi_core::log::replay(&dir).unwrap()).into_iter().filter(|r| r.resolved.is_none()).map(|r| r.id).collect();
        assert_eq!(ids(&ix, &dir), replayed);
        drop(log);

        std::fs::remove_dir_all(&dir).unwrap();
        assert!(ids(&ix, &dir).is_empty());
        EventLog::open(&dir, small()).unwrap().append(raised("rd_009")).unwrap();
        assert_eq!(ids(&ix, &dir), ["rd_009"], "another log in its place");
        assert!(ix.open(&[]).is_empty() && ix.0.lock().unwrap().is_empty(), "a mission no longer there is forgotten");
    }
}
