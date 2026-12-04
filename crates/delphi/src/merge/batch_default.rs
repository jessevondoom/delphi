//! Batching by default (spec 094 §19, slice S31).
//!
//! Given two or more pull requests (named, or the queue under `--all`), `delphi merge` builds a rollup of the ones that may be
//! batched (§13) without `--batch`; `--no-batch` keeps the serial path of §11.3.3, and one pull request takes the serial path as
//! before. These are the pure decisions: how many go in a rollup, and where each pull request goes once the choice is made.
//! Nothing here reads the forge or writes anything.

use super::rollup::{Choice, DEFAULT_BATCH};

/// How `delphi merge` takes `count` pull requests: `Some(n)` through a rollup of up to `n`, `None` one at a time. `explicit` is
/// `--batch[=N]`; `no_batch` is `--no-batch` (the parser refuses the two together).
pub fn size(explicit: Option<usize>, no_batch: bool, count: usize) -> Option<usize> {
    if no_batch {
        return None;
    }
    explicit.or((count >= 2).then_some(DEFAULT_BATCH))
}

/// Where each pull request goes once the choice is made (§19.2).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Route {
    /// A rollup is built from the choice's `chosen`.
    pub rollup: bool,
    /// Taken one at a time: after the rollup, or instead of one.
    pub serial: Vec<u64>,
    /// Left out only because the batch was full: not merged in this run; they wait for the next batch.
    pub waiting: Vec<u64>,
}

/// With fewer than two that may be batched, a rollup would cost a CI run and save none, so every pull request goes the serial
/// path, in the order given. Otherwise the chosen ones make the rollup, those skipped for a reason (gate-changing, red, a draft,
/// no approved spec...) go the serial path after it, which merges or refuses each as it always did, and those left out because
/// the batch was full wait.
pub fn route(choice: &Choice, numbers: &[u64]) -> Route {
    if choice.chosen.len() < 2 {
        return Route { rollup: false, serial: numbers.to_vec(), waiting: Vec::new() };
    }
    let chosen = |n: &u64| choice.chosen.iter().any(|c| c.pr == *n);
    let full = |n: &u64| choice.full.contains(n);
    Route {
        rollup: true,
        serial: numbers.iter().copied().filter(|n| !chosen(n) && !full(n)).collect(),
        waiting: numbers.iter().copied().filter(full).collect(),
    }
}

/// The serial remainder once the rollup ran: `serial` and then what the build left out (`dropped`, a conflict outside the closed
/// list or a moved head), in the order the pull requests were given, each once. The serial path merges a behind one as it is and
/// refreshes only one that conflicts with its base (§19.2 (b) read with §20.2); nothing is refreshed to join the rollup.
pub fn after_rollup(numbers: &[u64], serial: &[u64], dropped: &[u64]) -> Vec<u64> {
    numbers.iter().copied().filter(|n| serial.contains(n) || dropped.contains(n)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::merge::rollup::{Constituent, MAX_BATCH};

    fn chosen(prs: &[u64]) -> Vec<Constituent> {
        prs.iter().map(|n| Constituent { pr: *n, head_sha: format!("h{n}"), head_ref: format!("b{n}"), title: format!("t{n}"), spec: None }).collect()
    }

    #[test]
    fn two_or_more_batch_by_default_and_one_does_not() {
        assert_eq!(size(None, false, 2), Some(DEFAULT_BATCH));
        assert_eq!(size(None, false, 9), Some(DEFAULT_BATCH));
        assert_eq!(size(None, false, 1), None, "a single pull request is unchanged: the serial path");
        assert_eq!(size(None, false, 0), None);
    }

    #[test]
    fn no_batch_keeps_the_serial_path_and_an_explicit_size_wins() {
        assert_eq!(size(None, true, 4), None);
        assert_eq!(size(Some(MAX_BATCH), false, 3), Some(MAX_BATCH));
        assert_eq!(size(Some(2), false, 1), Some(2), "`--batch` on one pull request keeps its §13 meaning");
    }

    #[test]
    fn fewer_than_two_batchable_send_everything_down_the_serial_path() {
        let c = Choice { base_ref: "main".into(), chosen: chosen(&[6]), skipped: vec![(5, "it changes a gate".into())], full: Vec::new() };
        assert_eq!(route(&c, &[5, 6]), Route { rollup: false, serial: vec![5, 6], waiting: Vec::new() });
        assert_eq!(route(&Choice::default(), &[5, 6]).serial, vec![5, 6]);
    }

    #[test]
    fn the_rest_go_serial_after_the_rollup_and_a_full_batch_waits() {
        let c = Choice {
            base_ref: "main".into(),
            chosen: chosen(&[1, 3, 4, 5]),
            skipped: vec![(2, "it changes a gate".into()), (6, "the batch is full (4)".into()), (7, "the batch is full (4)".into())],
            full: vec![6, 7],
        };
        assert_eq!(route(&c, &[1, 2, 3, 4, 5, 6, 7]), Route { rollup: true, serial: vec![2], waiting: vec![6, 7] });
    }

    #[test]
    fn a_pull_request_the_build_left_out_joins_the_serial_path_in_order() {
        assert_eq!(after_rollup(&[1, 2, 3, 4], &[2], &[4, 1]), vec![1, 2, 4]);
        assert_eq!(after_rollup(&[1, 2], &[], &[]), Vec::<u64>::new());
    }

    /// §19.2 (b) read with §20.2: a pull request that is only behind joins the default rollup (nothing is refreshed to join it),
    /// and one that conflicts with its base is not chosen and takes the serial path, the only place it is refreshed.
    #[test]
    fn behind_ones_join_the_default_rollup_and_a_conflicting_one_takes_the_serial_path() {
        use crate::merge::fake::FakeForge;
        let forge = FakeForge::default();
        for n in 1..=4 {
            forge.with_ready_pr(n, &format!("{n:040x}"), &["README.md"]);
        }
        forge.st.borrow_mut().behind.insert(format!("{:040x}", 1), 3);
        forge.st.borrow_mut().behind.insert(format!("{:040x}", 2), 1);
        forge.edit(3, |p| p.mergeable = "CONFLICTING".into());
        forge.st.borrow_mut().paths.insert(4, vec!["REVIEW.md".into()]);
        let numbers = [1, 2, 3, 4];
        let max = size(None, false, numbers.len()).expect("two or more batch by default");
        let c = crate::merge::rollup::choose(&forge, &numbers, max);
        assert_eq!(route(&c, &numbers), Route { rollup: true, serial: vec![3, 4], waiting: Vec::new() });
        assert!(forge.st.borrow().merged.is_empty() && forge.st.borrow().labels.is_empty(), "choosing writes nothing");
    }
}
