//! The process-wide limits as Delphi is built, without `cfg(test)` (`specs/058` §24.8 P1-3(a), §28): the unit tests give each test
//! its own turn permits and launch record, so these check, against the library itself, that the build keeps one of each for the
//! whole process. Each limit is used by one test only in this binary, so the two never meet.

use delphi_engine::taint::{self, Taint};
use delphi_engine::turn_retrieval::{Permit, TURN_PERMITS};
use std::path::PathBuf;

/// `specs/058` §28: a host CLI's launch is decided on every home registered in the process, whatever thread registered it.
#[test]
fn a_launch_is_recorded_in_every_registered_home_whatever_thread_registered_it() {
    let (d1, d2) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (a, b) = (Taint::open(d1.path()), Taint::open(d2.path()));
    let _here = taint::register(&a);
    let there = {
        let b = b.clone();
        std::thread::spawn(move || taint::register(&b)).join().unwrap()
    };
    assert!(a.check().is_ok() && b.check().is_ok());
    let launch = taint::launch_in_process("a host CLI outside the sandbox").expect("both records written");
    assert!(a.check().is_err(), "the launch is in flight in the home registered on this thread");
    assert!(b.check().is_err(), "and in the home registered on another thread");
    drop(launch);
    assert!(a.check().is_ok() && b.check().is_ok(), "a launch whose process never started is closed in both");
    drop(there);
}

/// `specs/058` §24.8 P1-3(a): the turn permits are one limit for the process, whichever index a turn searches.
#[test]
fn the_turn_permits_are_one_limit_across_every_index() {
    assert_eq!(TURN_PERMITS, 4);
    let index = |i: usize| PathBuf::from(format!("/process-wide-limits/w{i}/local/state.db"));
    let mut held: Vec<Permit> = (0..TURN_PERMITS).map(|i| Permit::try_take(&index(i)).expect("free")).collect();
    assert!(Permit::try_take(&index(TURN_PERMITS)).is_none(), "a fifth turn on yet another index is refused");
    drop(held.pop());
    assert!(Permit::try_take(&index(TURN_PERMITS + 1)).is_some(), "a released permit is free again, for any index");
}
