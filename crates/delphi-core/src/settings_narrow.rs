//! Which settings moves narrow (`specs/146` §12.5 item 3, AC-15; `specs/138b` §12 item 5): the one function that decides, shared by
//! `delphi chat`'s `/settings` and `/pace` from a pipe or inside an agent seat, and by the app's `SETTINGS_FROM_APP` (138b C1).
//!
//! A move narrows when it cannot widen effective permissions, spend or providers: `reduce_motion` (either value), `pace` toward `frugal`
//! from the current value, and `solo` on. Every other move is refused, and so is any key not listed here. The list is fixed in code on
//! purpose: a key added to the daemon's settings is refused here until somebody decides it narrows.

/// The paces from the widest (`sprint`: spend goes where progress is fastest) to the narrowest (`frugal`: subscription and local
/// providers first). Only these exact words are understood; the daemon's aliases are not, so an alias is refused, never guessed.
const PACES: [&str; 3] = ["sprint", "balanced", "frugal"];

fn word(s: &str) -> String {
    s.trim().to_ascii_lowercase()
}

fn pace_rank(s: &str) -> Option<usize> {
    let w = word(s);
    PACES.iter().position(|p| *p == w)
}

/// Does setting `key` to `value` narrow, given `current`, the value of `key` the daemon reports now (`None` when it is not known)?
///
/// - `reduce_motion`: either value (`on`/`off` and the daemon's yes/no forms) narrows; nothing else.
/// - `pace`: a move to the same pace or toward `frugal` (`sprint` → `balanced` or `frugal`, `balanced` → `frugal`). With the current
///   pace unknown, only `frugal` itself, since nothing is narrower.
/// - `solo`: on only (peer consultations off); off widens.
/// - Any other key (`role_tier.*`, a reset, `mission_budget_usd`, anything unlisted): refused.
pub fn allowed(current: Option<&str>, key: &str, value: &str) -> bool {
    match key {
        "reduce_motion" => matches!(word(value).as_str(), "on" | "off" | "true" | "false" | "yes" | "no" | "1" | "0"),
        "pace" => match (pace_rank(value), current.and_then(pace_rank)) {
            (Some(to), Some(from)) => to >= from,
            (Some(to), None) => to == PACES.len() - 1,
            (None, _) => false,
        },
        "solo" => matches!(word(value).as_str(), "on" | "true"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_146_ac_15_only_moves_toward_frugal_and_the_listed_keys() {
        // Allowed: reduce motion either way, pace toward frugal from where it is, solo on.
        for (cur, key, value) in [
            (None, "reduce_motion", "on"),
            (Some("on"), "reduce_motion", "off"),
            (Some("sprint"), "pace", "balanced"),
            (Some("sprint"), "pace", "frugal"),
            (Some("balanced"), "pace", "frugal"),
            (Some("frugal"), "pace", "frugal"),
            (Some("Balanced"), "pace", " FRUGAL "),
            (None, "pace", "frugal"),
            (None, "solo", "on"),
        ] {
            assert!(allowed(cur, key, value), "{cur:?} {key} {value} narrows");
        }
        // Refused: every other move, and every key not listed.
        for (cur, key, value) in [
            (Some("frugal"), "pace", "balanced"),
            (Some("balanced"), "pace", "sprint"),
            (Some("frugal"), "pace", "sprint"),
            (None, "pace", "balanced"),
            (Some("sprint"), "pace", "efficient"),
            (Some("weird"), "pace", "balanced"),
            (None, "role_tier.architect", "frontier"),
            (None, "role_tier.architect", "fast"),
            (None, "role_tier.architect", "default"),
            (None, "reset", "architect"),
            (None, "mission_budget_usd", "1"),
            (None, "solo", "off"),
            (None, "solo", ""),
            (None, "reduce_motion", "sometimes"),
            (None, "permissions", "default"),
            (None, "", ""),
        ] {
            assert!(!allowed(cur, key, value), "{cur:?} {key} {value} is refused");
        }
    }
}
