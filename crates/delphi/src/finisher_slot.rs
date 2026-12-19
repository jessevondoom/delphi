//! The finisher's build slot (spec 135 §23.2.5, amendment 135-A9, slice A9-L2, with erratum E1 item 1). `forge finish --gates`
//! takes a slot as its own owner (`kind: finisher`) before it spawns any cargo process, records each cargo child in the entry's
//! `seen` right after the spawn, renews from a thread every `min(5 min, expect / 2)` and at each step boundary, defers its next
//! gate while the band is not `build` (for up to `--slot-wait`), and releases the slot after the last gate once no build process
//! of its entry lives. Coordination, never authority (§23.3): the slot grants nothing, and nothing here signals or stops a
//! process. The register, the attribution and the admission are A9-L1's (`forge_slots.rs`).

use crate::finisher_gates::SpawnHook;
use crate::forge_heavy::{self, Entry, Machine};
use crate::forge_slots::{self as slots, Band, Child, Owner, Seen, Setup};
use std::path::{Path, PathBuf};

/// The finisher's expected time (§23.2.5 item 1); its entry lapses at twice this unless renewed.
pub const EXPECT_MIN: u32 = 25;
/// `--slot-wait`'s default (§23.2.5 item 1), also the bound on a deferred gate (E1 item 1, Reading A).
pub const DEFAULT_SLOT_WAIT_SECS: u64 = 10 * 60;

/// How often the renewal thread renews: `min(5 min, expect / 2)` (§23.2.5 item 2).
pub fn renew_every_secs(expect_min: u32) -> u64 {
    (5 * 60).min(expect_min as u64 * 60 / 2)
}

/// A slot this finisher holds.
#[derive(Debug, Clone)]
pub struct FinisherSlot {
    pub dir: PathBuf,
    pub id: String,
    pub owner: Owner,
    pub expect_min: u32,
}

pub struct TakeArgs<'a> {
    pub dir: &'a Path,
    /// `gates <branch>`.
    pub what: String,
    pub by: String,
    pub repo: Option<String>,
    pub wait_secs: u64,
    pub setup: &'a Setup,
}

/// Take a slot as the finisher's own owner (§23.2.5 item 1), polling every 10 s for up to `wait_secs`, saying once on standard
/// error (and in `notes`) that it waits. `Err` is the refusal: no slot, or a register that cannot be read (never a pass).
pub fn take(a: &TakeArgs, m: &dyn Machine, clock: &dyn Fn() -> i64, sleep: &mut dyn FnMut(u64), notes: &mut Vec<String>) -> Result<FinisherSlot, String> {
    let mut waited = 0u64;
    let mut said = false;
    loop {
        let now = clock();
        let load = m.load();
        type Refused = (String, u32, u32, Vec<String>);
        let (res, n) = forge_heavy::with_register(a.dir, now, m, false, |file, acct, snap, notes| {
            let me = m.my_pid();
            let Some(p) = snap.procs.get(&me) else { return Ok((Err((format!("this process {} is not in the process table", me), 0, 0, Vec::new())), false)) };
            // The session root above, when one resolves, is for display only (§23.2.3 item 3).
            let host = slots::owner_walk(snap, &m.daemons(), me).ok().and_then(|o| o.host);
            let owner = Owner { pid: me, started: p.start, kind: "finisher".into(), host };
            let mut id = slots::new_id(now);
            for _ in 0..16 {
                if !file.entries.iter().any(|e| e.id == id) {
                    break;
                }
                id = slots::new_id(now);
            }
            if file.entries.iter().any(|e| e.id == id) {
                return Err(format!("no free slot id after 16 tries ({} is taken)", id));
            }
            let cand = Entry {
                id: id.clone(),
                what: a.what.clone(),
                by: a.by.clone(),
                pid: me,
                pid_start: p.start,
                repo: a.repo.clone(),
                started: delphi_core::time::format_unix_millis(now, 0),
                expect_min: EXPECT_MIN,
                until: delphi_core::time::format_unix_millis(now + 2 * 60 * EXPECT_MIN as i64, 0),
                slot: Some(true),
                owner: Some(owner.clone()),
                admitted: Some(true),
                ..Entry::default()
            };
            let before = slots::capacity(file, acct, snap, a.setup);
            // Attribution as it is with this finisher's entry recorded, so the `cargo run` that launched it is not charged
            // beside the finisher's own slot (A9-L2, Needs an erratum).
            let mut with_cand = forge_heavy::File { version: file.version, entries: file.entries.clone() };
            with_cand.entries.push(cand.clone());
            let acct = slots::account(snap, &with_cand, &m.daemons());
            match slots::admit(file, &acct, snap, a.setup, load, cand, false, now, notes) {
                Ok(_) => Ok((Ok(FinisherSlot { dir: a.dir.to_path_buf(), id, owner, expect_min: EXPECT_MIN }), true)),
                Err(why) => Ok((Err::<FinisherSlot, Refused>((why, before.used, before.slots, file.entries.iter().map(|e| e.what.clone()).collect())), false)),
            }
        })?;
        notes.extend(n);
        match res {
            Ok(s) => return Ok(s),
            Err((why, _, 0, _)) => return Err(why),
            Err((why, used, n, whats)) => {
                if waited + slots::POLL_SECS > a.wait_secs {
                    return Err(why);
                }
                if !said {
                    let line = format!("waiting for a build slot ({}/{} in use: {}; band {})", used, n, if whats.is_empty() { "none".into() } else { whats.join(", ") }, slots::band(load, &a.setup.cfg).key());
                    eprintln!("{}", line);
                    notes.push(line);
                    said = true;
                }
                sleep(slots::POLL_SECS);
                waited += slots::POLL_SECS;
            }
        }
    }
}

impl FinisherSlot {
    fn find(&self, file: &forge_heavy::File) -> Option<usize> {
        file.entries.iter().position(|e| e.id == self.id && e.owner.as_ref().is_some_and(|o| o.key() == self.owner.key()))
    }

    /// Record the cargo child `pid` right after its spawn, under the lock (§23.2.5 item 2): the entry's `child` (for display)
    /// and a top-level `seen` record with its start time. A child already gone from the table has ended: nothing to record.
    /// A child that cannot be read, or an entry that is gone, is an error: a failed record never passes.
    pub fn record_child(&self, pid: u32, m: &dyn Machine, now: i64) -> Result<(), String> {
        let pid = pid as i32;
        let (res, _) = forge_heavy::with_register(&self.dir, now, m, false, |file, _, snap, _| {
            let Some(i) = self.find(file) else { return Ok((Err(format!("slot {} is no longer in the register", self.id)), false)) };
            let start = match snap.procs.get(&pid) {
                Some(p) => p.start,
                None if snap.unreadable.iter().any(|u| u.0 == pid) => return Ok((Err(format!("process {} cannot be read", pid)), false)),
                None => return Ok((Ok(()), false)),
            };
            let e = &mut file.entries[i];
            e.child = Some(Child { pid, start });
            match e.seen.iter_mut().find(|s| s.pid == pid && s.start == start) {
                Some(s) => s.top = true,
                None => e.seen.push(Seen { pid, start, top: true }),
            }
            Ok((Ok(()), true))
        })?;
        res
    }

    /// Move `until` to `now + 2 × expect` (§23.2.3 item 7), only while the entry is live and this finisher's.
    pub fn renew(&self, m: &dyn Machine, now: i64) -> Result<(), String> {
        let (res, _) = forge_heavy::with_register(&self.dir, now, m, false, |file, _, _, _| {
            let Some(i) = self.find(file) else { return Ok((Err(format!("slot {} is no longer in the register", self.id)), false)) };
            file.entries[i].until = delphi_core::time::format_unix_millis(now + 2 * 60 * self.expect_min as i64, 0);
            Ok((Ok(()), true))
        })?;
        res
    }

    /// Release after the last gate (§23.2.5 item 4): removed when no build process of the entry lives; otherwise left, and the
    /// first read after the last of them ends drops it (its owner, this finisher, is then gone). Returns the line to print.
    pub fn release(&self, m: &dyn Machine, now: i64) -> Result<String, String> {
        let (res, _) = forge_heavy::with_register(&self.dir, now, m, false, |file, acct, snap, _| {
            let Some(i) = self.find(file) else { return Ok((format!("slot {}: already gone from the register", self.id), false)) };
            if let Some(why) = slots::release_blocker(file, acct, snap, self.owner.key(), i) {
                return Ok((format!("{}; the slot is left and clears itself once that process has ended", why), false));
            }
            file.entries.remove(i);
            Ok((format!("slot {} released", self.id), true))
        })?;
        Ok(res)
    }
}

/// Run `f` while a thread renews `slot` every [`renew_every_secs`] (§23.2.5 item 2). A failed renewal in the thread is not
/// fatal there: the next step boundary renews too, and refuses the next gate if the slot is gone.
pub fn with_renewer<T>(slot: &FinisherSlot, m: &(dyn Machine + Sync), clock: &(dyn Fn() -> i64 + Sync), f: impl FnOnce() -> T) -> T {
    let every = std::time::Duration::from_secs(renew_every_secs(slot.expect_min));
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    std::thread::scope(|sc| {
        sc.spawn(move || {
            while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(every) {
                let _ = slot.renew(m, clock());
            }
        });
        let out = f();
        drop(tx);
        out
    })
}

/// What the slot does around each cargo child of the gates ([`SpawnHook`]).
pub struct Hook<'a> {
    pub slot: &'a FinisherSlot,
    pub m: &'a dyn Machine,
    pub setup: &'a Setup,
    pub clock: &'a dyn Fn() -> i64,
    pub sleep: &'a mut dyn FnMut(u64),
    /// The bound on a deferred gate: `--slot-wait` (E1 item 1, Reading A).
    pub wait_secs: u64,
    pub notes: Vec<String>,
}

impl SpawnHook for Hook<'_> {
    /// Renew at the step boundary, then read the band; outside `build`, poll every 10 s (renewing) for up to `wait_secs`, then
    /// refuse with `band <band>` (E1 item 1).
    fn before_cargo(&mut self) -> Result<(), String> {
        let mut waited = 0u64;
        loop {
            self.slot.renew(self.m, (self.clock)()).map_err(|e| format!("the build slot was lost: {}", e))?;
            let b = slots::band(self.m.load(), &self.setup.cfg);
            if b == Band::Build {
                return Ok(());
            }
            if waited == 0 {
                let line = format!("band {}: the next gate waits for the build band (up to {} min; the slot is kept)", b.key(), self.wait_secs.div_ceil(60));
                eprintln!("{}", line);
                self.notes.push(line);
            }
            if waited + slots::POLL_SECS > self.wait_secs {
                return Err(format!("band {}", b.key()));
            }
            (self.sleep)(slots::POLL_SECS);
            waited += slots::POLL_SECS;
        }
    }

    /// `CARGO_BUILD_JOBS=<build_jobs>` and `AGENTS.md`'s lean variables, set in the spawn (§23.2.5 item 3).
    fn env(&self) -> Vec<(String, String)> {
        vec![("CARGO_BUILD_JOBS".into(), self.setup.cfg.build_jobs.0.to_string()), ("CARGO_INCREMENTAL".into(), "0".into()), ("CARGO_PROFILE_DEV_DEBUG".into(), "0".into())]
    }

    fn spawned(&mut self, pid: u32) -> Result<(), String> {
        self.slot.record_child(pid, self.m, (self.clock)())
    }
}

#[cfg(test)]
#[path = "finisher_slot_tests.rs"]
mod tests;
