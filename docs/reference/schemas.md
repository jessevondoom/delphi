# Machine-readable schemas

[`schemas/`](../../schemas/) holds [JSON Schema](https://json-schema.org/) (draft 2020-12) files for the formats other programs read or write. Use them to validate a file before Delphi sees it, to generate types, or to give an editor completion. TOML and YAML files are validated after parsing them to JSON.

| Schema | Validates | Authority |
| :-- | :-- | :-- |
| [`config.schema.json`](../../schemas/config.schema.json) | `config.toml` | shape and enumerations; `delphi doctor` is authoritative |
| [`bundle.schema.json`](../../schemas/bundle.schema.json) | `bundle.toml` (schema 1) | shape and the trust-key refusals; `delphi bundle validate` also checks files, secrets and signatures |
| [`source-meta.schema.json`](../../schemas/source-meta.schema.json) | the `meta.json` of a bundle's `sources/<id>/` | [`specs/023`](../../specs/023-org-bundle-standard.md) §2.1, [`specs/055`](../../specs/055-the-central-library-sources-claims-and-pages.md) §3.2.1; `delphi bundle validate` owns the licence warnings and the `private` check |
| [`event-envelope.schema.json`](../../schemas/event-envelope.schema.json) | one line of a mission event log, and the lines of `delphi run --jsonl` | [`specs/005`](../../specs/005-console-and-narrator-tui.md) §2.2; the `source_hash` of a `learn.staged` payload, [`specs/083`](../../specs/083-learning-signals-and-host-diagnostics.md) §5 |
| [`handoff-envelope.schema.json`](../../schemas/handoff-envelope.schema.json) | the handoff between agents | [`specs/001`](../../specs/001-governance-and-manifests.md) §4 |
| [`messenger-envelope.schema.json`](../../schemas/messenger-envelope.schema.json) | the messenger envelope every message between agents travels in: `kind`, a code-set `route` (`internal` or `cross_session`) and `xenia_tier: local`, role IDs in `from` and `to`, code-set `provenance`, the payload by reference and its canonical blake3 | [`specs/001`](../../specs/001-governance-and-manifests.md) §6E.2 and §6F.1; written only by the daemon; approves nothing, raises no trust |
| [`research-result.schema.json`](../../schemas/research-result.schema.json) | what `research_result` returns to a host agent | [`specs/066`](../../specs/066-mcp-research-endpoint-and-role-identity.md) §4 |
| [`research-record.schema.json`](../../schemas/research-record.schema.json) | `record.json` of a research topic (`research/topics/<topic-id>/` in the workspace or in a registered project) | [`specs/112`](../../specs/112-one-research-record-a-single-runner-topics-that-persist-and-claims-that-reach-the-library.md) §2; written as the run goes; `external_untrusted` data, never an instruction |
| [`record-research.schema.json`](../../schemas/record-research.schema.json) | the input of the MCP tool `record_research`: research a host did with its own tools | [`specs/113`](../../specs/113-host-led-research-ingest-a-record-tool-and-workers-that-can-capture.md) §2; the tool declares the same schema; stored `noted`, not validated |
| [`xenia-record.schema.json`](../../schemas/xenia-record.schema.json) | the YAML frontmatter of a Xenia record (`memory`, `endorsement`, `tombstone`) | [`specs/012`](../../specs/012-xenia-record-schema.md); shape only, the verifier also checks signatures, limits and string hygiene |
| [`xenia-sidecar.schema.json`](../../schemas/xenia-sidecar.schema.json) | a record's `.sig.json` | [`specs/012`](../../specs/012-xenia-record-schema.md) §3 |
| [`agent-manifest.schema.json`](../../schemas/agent-manifest.schema.json) | the frontmatter of `agents/<role>/AGENT.md` | [`specs/001`](../../specs/001-governance-and-manifests.md) |
| [`skill-manifest.schema.json`](../../schemas/skill-manifest.schema.json) | the frontmatter of `skills/<name>/SKILL.md` (`load_when`: spec 106 §14.2; `load_when.commands`: §15) | [`specs/001`](../../specs/001-governance-and-manifests.md) |
| [`memory-entry.schema.json`](../../schemas/memory-entry.schema.json) | the optional `kind`, `created`, `last_confirmed`, `valid_until` frontmatter of a staged note, lesson or rules file | [`specs/050`](../../specs/050-memory-lifecycle-types-supersession-and-trace-mining.md) ML-1; the program also checks the date order |
| [`validation-set.schema.json`](../../schemas/validation-set.schema.json) | the operator's labelled claim set and the verdict results file | [`specs/040`](../../specs/040-validator-role-and-fact-ratification.md) §15.4; see [`validation-set.md`](validation-set.md) |
| [`seat-receipt.schema.json`](../../schemas/seat-receipt.schema.json) | the payload of a `seat.receipt` event: which model a carrier reported serving, its family from `model-families.toml`, what the seat was offered, a prompt hash, tokens, outcome | [`specs/091`](../../specs/091-seats-families-and-outside-launch.md) SR-1; written only by the daemon; no text, no arguments |
| [`authorization-request.schema.json`](../../schemas/authorization-request.schema.json) | the payload of an `authorization.request.staged` event: a request that the operator authorize a few exact commands for a headless test, inert at tier L0, with the requester and the taint the daemon computed | [`specs/092`](../../specs/092-operator-authorized-tests.md) TA-0; written only by the daemon; grants nothing |
| [`authorization-record.schema.json`](../../schemas/authorization-record.schema.json) | `operator/authorizations.json`, the store of the operator's test authorizations, pinned by hash in `operator/ratified.lock` | [`specs/092`](../../specs/092-operator-authorized-tests.md) TA-1; written only by `delphi test authorize` and `revoke`; a record's argument vector is symbolic (`token_scheme` 1: `@snapshot`, `@snapshot/<rel>`, `@scratch`, `@canary`, `@operator_home`) and pins the snapshot's tree hash (S2d2a); a run that carries one still denies every card |
| [`prompt-log.schema.json`](../../schemas/prompt-log.schema.json) | one line of the daemon's artifact prompt log (`local/artifact-log/<mission>/artifact-prompts.jsonl`) | [`specs/070`](../../specs/070-spec-gate-scope-and-artifact-prompt-log.md) §3 |
| [`tracker-slice.schema.json`](../../schemas/tracker-slice.schema.json) | the frontmatter of a per-slice tracker file, `missions/2026-10-23-foundational-design/tracker/<spec>/<slice>.md` (`state`, `date`, optional `pr` and `title`; for a retrieval change, `eval_before` and `eval_after` or `eval_waived`, [`specs/140`](../../specs/140-a-golden-set-for-retrieval-recall-ndcg-a-baseline-and-a-gate-on-every-retrieval-change.md) §2.4) | [`specs/135`](../../specs/135-the-forge-first-cut-slice-claims-a-finisher-and-a-cross-family-review-that-runs-the-tests.md) §14.10; `delphi lint` also checks the path and the spec number; `delphi forge tracker` shows them with the table's rows |
| [`forge-preflight.schema.json`](../../schemas/forge-preflight.schema.json) | what `delphi forge preflight <PR> --json` prints: each check of the table (`spec-links`, `spec-approved`, `base`, `gates`, `merge-state`, `ci-present`, `ci-green`, `dry-run`) with its state and `next`, the verdict, and the next command (`run`, `say`, `who`) | [`specs/135`](../../specs/135-the-forge-first-cut-slice-claims-a-finisher-and-a-cross-family-review-that-runs-the-tests.md) §15.2; read-only output, it decides nothing |
| [`ci-why.schema.json`](../../schemas/ci-why.schema.json) | what `delphi ci why <run | PR> --json` prints: the class (`no-run`, `starvation`, `outage`, `flake`, `failure`, `green`, `pending`, or null when none fits), the evidence, the first failure (job, step, test, assertion), whether it touches the diff, and the next command (`run`, `say`, `who`) | [`specs/135`](../../specs/135-the-forge-first-cut-slice-claims-a-finisher-and-a-cross-family-review-that-runs-the-tests.md) §15.4; read-only output, it decides nothing |
| [`spec-current.schema.json`](../../schemas/spec-current.schema.json) | one file of `compiled/specs/data/` (written by `delphi specs compile`): a spec's stem, title, group, a quoted summary and status line with byte spans, a hash of the source, and its outline | [`specs/088`](../../specs/088-spec-compile-and-current-set.md) §4.2; derived and never the authority; refuses any approval field |

Where the program is stricter than a schema can say (cross-references, hashes, signatures, dates relative to today), the program wins. A schema is a contract for what a file *looks like*, not a promise that Delphi will accept it.

## Examples

Validate a config with [`check-jsonschema`](https://github.com/python-jsonschema/check-jsonschema) (it reads TOML directly):

```sh
check-jsonschema --schemafile schemas/config.schema.json ~/.delphi/workspaces/work/config.toml
check-jsonschema --schemafile schemas/bundle.schema.json my-bundle/bundle.toml
```

Validate an event log line with any JSON Schema library: parse the line as JSON and check it against `schemas/event-envelope.schema.json`. The session logs are under `local/sessions/<id>/` in the workspace (older ones stay under `local/missions/<id>/`) and are written only by the daemon.

Each schema's `$id` is stable and its `description` names the specification and the source file that implement it.

## How they are kept honest

`cargo test -p delphi --test docs` checks that every schema is itself valid; that the example config, the golden bundle, every `AGENT.md` and every `SKILL.md` in this repository satisfy their schemas; and that hand-built records, events and handoffs pass while wrong ones (an agent event without its routing fields, a Xenia record claiming a trust tier, a bundle that grants permissions) fail. When you change a format, change its schema in the same pull request.

## Not covered

The event *payloads* (each event type's `payload` object) are not yet individually specified here, and neither are the JSON-RPC methods between the clients and the daemon; the envelope schema constrains only the common fields. The `delphi kb serve` HTTP API (`/v1/search`, `/v1/doc`, `/v1/image`, `/v1/documents`, `/v1/collections`, `/v1/health`) is described in [`specs/004`](../../specs/004-memory-and-coaching.md) and [`028`](../../specs/028-knowledge-window.md) and has no OpenAPI file yet.
