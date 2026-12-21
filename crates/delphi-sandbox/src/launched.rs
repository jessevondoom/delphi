//! The processes Delphi itself launched (a span, a host session, a tool command), by process id.
//!
//! The daemon asks it whether a connecting peer descends from one (`specs/058` §27.3 item 4, the span-descendant check). A process
//! is in the set from its spawn until its [`Launched`] guard is dropped. The set is process-wide: every launcher of this daemon
//! registers here.

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};

static LAUNCHED: LazyLock<Mutex<HashSet<i32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

type Hook = Box<dyn Fn(i32)>;

thread_local! {
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
}

/// A launched process, in the set until this is dropped.
#[derive(Debug)]
pub struct Launched(i32);

impl Drop for Launched {
    fn drop(&mut self) {
        LAUNCHED.lock().unwrap().remove(&self.0);
    }
}

/// Record a process Delphi just started. The thread's [`while_spawning`] hook, if any, is told its id.
pub fn register(pid: i32) -> Launched {
    LAUNCHED.lock().unwrap().insert(pid);
    HOOK.with(|h| {
        if let Some(f) = h.borrow().as_ref() {
            f(pid);
        }
    });
    Launched(pid)
}

/// Whether `pid` is a process Delphi launched and has not seen end.
pub fn is_launched(pid: i32) -> bool {
    LAUNCHED.lock().unwrap().contains(&pid)
}

/// Run `f`, telling `hook` the id of every process this thread registers meanwhile (the taint tracks an unsandboxed command's group).
pub fn while_spawning<R>(hook: impl Fn(i32) + 'static, f: impl FnOnce() -> R) -> R {
    HOOK.with(|h| *h.borrow_mut() = Some(Box::new(hook)));
    let r = f();
    HOOK.with(|h| *h.borrow_mut() = None);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_is_launched_until_its_guard_drops_and_the_hook_sees_it() {
        let seen = std::rc::Rc::new(std::cell::Cell::new(0));
        let s = seen.clone();
        let g = while_spawning(move |p| s.set(p), || register(i32::MAX - 3));
        assert_eq!(seen.get(), i32::MAX - 3);
        assert!(is_launched(i32::MAX - 3));
        drop(g);
        assert!(!is_launched(i32::MAX - 3));
        let _ = register(i32::MAX - 4);
        assert_eq!(seen.get(), i32::MAX - 3, "the hook ended with its scope");
    }
}
