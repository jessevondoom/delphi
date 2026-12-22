#!/usr/bin/env bash
# specs/141 AC-13: run every registered sink proof (egress.rs `SINKS`, and the app's page export) and require that each one RAN and
# PASSED. Each is run by its fully qualified name with `--exact`, in its own test target, and counts only when Cargo exits 0 and the
# output holds exactly that test as `ok` and exactly one pass. A proof that is cfg-disabled, ignored, renamed or only matched by a
# similar name runs zero tests and fails here.
# `label::tests::the_lift_requires_every_sink_test` checks that this list is the registry's, and that each name is in its proof's module.
set -u
fail=0
# run <test name> <cargo args...>  (the test name is the last thing passed after `--`)
run() {
  local name="$1"; shift
  local out status
  out=$("$@" -- --exact "$name" 2>&1); status=$?
  if [ "$status" -eq 0 ] \
    && [ "$(printf '%s\n' "$out" | grep -Ec "^test ${name} \.\.\. ok$")" -eq 1 ] \
    && printf '%s\n' "$out" | grep -Eq 'test result: ok\. 1 passed; 0 failed; 0 ignored'; then
    echo "ok    $name"
  else
    echo "FAIL  $name (cargo exit $status; it did not run exactly once and pass)"; fail=1
  fi
}
for t in \
  artifacts::tests::sink_document_follows_its_row \
  egress::sink_d_tests::sink_repository_check_follows_its_row \
  egress::sink_tests::sink_bibliography_follows_its_row \
  egress::sink_tests::sink_bundle_follows_its_row \
  egress::sink_tests::sink_clipboard_follows_its_row \
  egress::sink_tests::sink_off_machine_client_follows_its_row \
  egress::sink_tests::sink_page_export_follows_its_row \
  egress::sink_tests::sink_remote_serve_returns_no_labelled_document \
  egress::sink_tests::sink_seed_export_writes_no_labelled_vector \
  egress::sink_tests::sink_xenia_follows_its_row \
  harness_run::tests::sink_outbound_card_names_the_marks \
  ; do
  run "$t" cargo test --locked -p delphi-engine --lib
done
# the app's suite is its own crate
run sink::tests::export_refuses_a_private_page cargo test --locked --manifest-path app/src-tauri/Cargo.toml --lib
exit $fail
