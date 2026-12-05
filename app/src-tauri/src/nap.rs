//! Keeping the app out of App Nap while it is attached to a daemon (spec 138a §2.4 item 6; the operator, 2026-12-05: "yes turn
//! off app nap").
//!
//! Spike X1 found that with App Nap on, a hidden app is starved as a whole: its priority drops to the band App Nap gives a hidden
//! app, the bridge thread and its timers stop with WebKit, and events are not handled at all. With it off, every event of every
//! hidden state reached the window, none lost or reordered. So while the bridge is attached, the app holds an `NSProcessInfo`
//! activity with `NSActivityUserInitiatedAllowingIdleSystemSleep`: App Nap leaves the process alone, and the Mac may still sleep
//! when idle. It is core Foundation API (no plugin, no notification, no entitlement), it is held only while attached and given
//! back when the connection ends, and it works the same in `tauri dev` and in the bundled app. The Info.plist key
//! `NSAppSleepDisabled`, which X1's second run used, would turn App Nap off for the app's whole life, attached or not, and only in
//! a bundle that carries the key; the activity is the narrower switch. Its energy cost is not measured (spec 138a §8 item 1).
//!
//! On other systems there is no App Nap and nothing is held.

use std::sync::Mutex;

/// The reason macOS records for the activity (shown by `pmset -g assertions` and in Activity Monitor's energy view).
pub const REASON: &str = "Delphi is attached to a daemon and shows its cards and work as they happen";

#[cfg(target_os = "macos")]
mod mac {
    use objc2::rc::Retained;
    use objc2::runtime::{NSObjectProtocol, ProtocolObject};
    use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

    /// The token `beginActivityWithOptions:reason:` returns; the activity lasts until it is handed back to `endActivity:`.
    pub struct Activity(Retained<ProtocolObject<dyn NSObjectProtocol>>);

    // SAFETY: the token is an opaque object that is only ever handed back to `NSProcessInfo`, whose activity methods Apple
    // documents as safe to call from any thread. It is never messaged otherwise, and it is held behind a `Mutex`.
    unsafe impl Send for Activity {}

    pub fn begin(reason: &str) -> Activity {
        let token = NSProcessInfo::processInfo().beginActivityWithOptions_reason(NSActivityOptions::UserInitiatedAllowingIdleSystemSleep, &NSString::from_str(reason));
        Activity(token)
    }

    pub fn end(a: Activity) {
        // SAFETY: `a.0` is the token `beginActivityWithOptions:reason:` returned, ended once (it is moved in here).
        unsafe { NSProcessInfo::processInfo().endActivity(&a.0) }
    }
}

#[cfg(not(target_os = "macos"))]
mod mac {
    pub struct Activity;
    pub fn begin(_reason: &str) -> Activity {
        Activity
    }
    pub fn end(_a: Activity) {}
}

/// Holds the activity while the bridge is attached. `attached(true)` again while held changes nothing; `attached(false)` ends it.
#[derive(Default)]
pub struct Nap {
    held: Mutex<Option<mac::Activity>>,
}

impl Nap {
    pub fn new() -> Nap {
        Nap::default()
    }

    /// The bridge's connection changed: hold the activity while attached, give it back when not.
    pub fn attached(&self, yes: bool) {
        let mut held = self.held.lock().unwrap();
        match (yes, held.is_some()) {
            (true, false) => *held = Some(mac::begin(REASON)),
            (false, true) => {
                if let Some(a) = held.take() {
                    mac::end(a);
                }
            }
            _ => {}
        }
    }

    /// Whether the app is kept out of App Nap now.
    pub fn held(&self) -> bool {
        self.held.lock().unwrap().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The activity is real on macOS: this begins and ends it in the test process.
    #[test]
    fn spec_138a_l1_app_nap_is_held_only_while_attached_and_never_twice() {
        let nap = Nap::new();
        assert!(!nap.held(), "nothing is held before the bridge attaches");
        nap.attached(false);
        assert!(!nap.held());
        nap.attached(true);
        assert!(nap.held());
        nap.attached(true);
        assert!(nap.held(), "a second `connected` keeps the one activity");
        nap.attached(false);
        assert!(!nap.held(), "a lost connection gives it back");
        nap.attached(true);
        assert!(nap.held(), "and a reconnect holds it again");
        nap.attached(false);
    }
}
