#!/usr/bin/env bash
# specs/141 AC-13: run every registered sink proof (egress.rs `SINKS`, and the app's page export) and require that each one RAN and
# PASSED: exactly one test ran under its name. A proof that is cfg-disabled, ignored or renamed runs zero tests and fails here.
# `label_tests::the_lift_requires_every_sink_test` checks that this list is the registry's.
set -u
fail=0
run() { # <label> <cargo args...> -- <test name>
  local name="${*: -1}" out
  out=$("${@:1:$#-1}" -- "$name" 2>&1)
  if echo "$out" | grep -Eq 'test result: ok\. 1 passed; 0 failed; 0 ignored'; then
    echo "ok    $name"
  else
    echo "FAIL  $name (did not run exactly once and pass)"; fail=1
  fi
}
for t in \
  sink_page_export_follows_its_row \
  sink_bundle_follows_its_row \
  sink_bibliography_follows_its_row \
  sink_document_follows_its_row \
  sink_clipboard_follows_its_row \
  sink_off_machine_client_follows_its_row \
  sink_xenia_follows_its_row \
  sink_seed_export_writes_no_labelled_vector \
  sink_remote_serve_returns_no_labelled_document \
  sink_repository_check_follows_its_row \
  sink_outbound_card_names_the_marks \
  ; do
  run cargo test -q --locked -p delphi-engine --lib "$t"
done
# the app's suite is its own crate
run cargo test -q --locked --manifest-path app/src-tauri/Cargo.toml export_refuses_a_private_page
exit $fail
