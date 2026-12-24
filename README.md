<h1 align="center">Rollback Readiness Checker</h1>

<p align="center">Founder: D. R. Dison (https://www.linkedin.com/in/d-r-dison)</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-Apache--2.0-blue?style=for-the-badge" alt="license Apache--2.0">
  <img src="https://img.shields.io/badge/language-Rust-orange?style=for-the-badge" alt="language Rust">
  <img src="https://img.shields.io/badge/version-0.1.0-blue?style=for-the-badge" alt="version 0.1.0">
</p>

<p align="center"><strong>Before you need a rollback, check that everything the previous release needs still exists and still has the recorded hash.</strong></p>

---

## The problem

Teams say they can roll back to the previous model. Often nobody has checked that the model file, container image, feature schema, preprocessing files, configuration, data snapshot and other dependencies of that release are still there. The first rollback attempt, during an outage, is a bad time to find out.

`rollback_readiness_checker` reads the previous release's **manifest** (a list of its parts and their hashes) and an **offline listing** of what is stored now, and says whether the rollback is provable.

It proves existence and hashes. It does **not** load the model, roll anything back, or call any registry.

## Install

```
cargo build --release
cargo build --release --features cloud_storage   # also read and write gs://, s3:// and abfss://
```

## Use

```
cd conformance/inputs
rollback_readiness_checker check --previous release_old.json --current release_new.json --listing artifact_listing.json
rollback_readiness_checker record --previous release_old.json --listing artifact_listing.json --output readiness.json
rollback_readiness_checker check_schema --previous release_old.json
```

| Option | Meaning |
|---|---|
| `--as_of 2026-12-24T12:00:00Z` | the time the check is as of (default: now), for repeatable output |
| `--maximum_listing_age_days 7` | warn when the listing is older |
| `--output_format json` or `text` | for `check` |
| `--current` | optional for `record`; without it the feature schema is reported as `not_checked` |
| `--previous_record` | optional for `record`; links the new record to an earlier one by hash |

| Exit code | Meaning |
|---|---|
| 0 | rollback provable (or, for `check_schema`, a valid manifest) |
| 1 | something is missing, changed, unverifiable or incompatible, or the rollout plan has a defect |
| 2 | usage, configuration or schema error, including a repeated JSON key |
| 3 | an input cannot be read or an output cannot be written |
| 4 | internal error |

## The inputs

A release manifest (all hashes are `sha256:` plus 64 lowercase hexadecimal characters):

```json
{"manifest_version": 1, "release_identifier": "model-7",
 "model": {"reference": "store/model-7.onnx", "hash": "sha256:..."},
 "container_image": {"reference": "registry.test/serve:7", "digest": "sha256:..."},
 "feature_schema": {"reference": "store/features-7.json", "hash": "sha256:..."},
 "preprocessing_artifacts": [{"name": "scaler", "reference": "store/scaler-7.pkl", "hash": "sha256:..."}],
 "configuration": {"reference": "store/config-7.json", "hash": "sha256:..."},
 "data_snapshot": {"reference": "store/snapshot-7", "hash": "sha256:..."},
 "dependencies": []}
```

If no immutable data snapshot exists, write `"data_snapshot": {"no_immutable_snapshot_reason": "..."}`. It is recorded as a stated limit and is **not** a pass.

The current manifest has the same form and may add `accepted_feature_schema_hashes` and a `rollout_plan`.

A listing is exported from your own registry or storage service:

```json
{"listing_version": 1, "captured_at": "2026-12-24T09:00:00Z",
 "entries": [{"reference": "store/model-7.onnx", "hash": "sha256:..."}]}
```

A reference resolves only when the listing has exactly the same text. An entry without a hash cannot be verified. This version has no command that makes a listing.

## Results

Each item is `verified`, `missing`, `changed`, `hash_not_listed`, `no_immutable_snapshot` or `image_reference_disagrees`. Only `verified` passes.

The feature schema of the previous release is compatible when its hash equals the current one or is listed in `accepted_feature_schema_hashes`. Schemas are not compared field by field.

The rollout plan check reports `rollout_plan_empty`, `canary_step_without_rollback_target`, `rollback_target_not_previous_release` and `rollout_traffic_decreases`.

Warnings (`listing_is_stale`, `listing_from_the_future`, `same_release_identifier`, `feature_schema_compatibility_not_checked`) never change the exit code.

The hash chain of records shows that an earlier record was edited only if you keep the chain. It is not a signature.

## Compatibility

| Place | Read | Write | How it was tested |
|---|---|---|---|
| Local files (Linux) | yes | yes | tests on one Linux computer |
| `s3://` | yes | yes | emulator moto only |
| `abfss://` | yes | yes | emulator Azurite only, blob interface |
| `gs://` | yes | not verified | read tested on the emulator fake-gcs-server only; it refuses the upload |

No real cloud was ever contacted. macOS and Windows are untested. Cloud addresses need `--features cloud_storage` and use each platform's standard credential settings.

`STORAGE_EMULATOR_HOST` is for local test emulators only: when set, no real Google credential is used and plain http is allowed. Never set it in production.

## Limits

Manifest at most 5 mebibytes; listing and record at most 32 mebibytes; listing at most 200,000 entries. Local inputs must be ordinary files, and a local output may not be a link, folder, device or one of the inputs.

## Tests

```
cargo test
cargo test --all-features                     # emulator tests print a skip note
EMULATOR_TESTS=1 cargo test --all-features    # needs moto 5001, fake-gcs-server 4443, Azurite 10000
python3 conformance/tools/check_comments.py
```

Measured for version 0.1.0: 28 tests with default features, 34 with all features and the emulators, all passing; 14 byte-exact conformance cases.

## Documents

- `docs/` holds the seven DSPARCD documents (Definition to Demonstration)
- `schemas/` holds the JSON schemas
- `paper/` holds the scientific paper
- `CONSTITUTION.md` holds the rules of the tool family

License: Apache-2.0.
