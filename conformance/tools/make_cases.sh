#!/bin/sh
# Stop on the first failure of this script itself - Purpose: Never record from a broken setup
set -u
# Go to the conformance folder - Purpose: Paths below are relative to it
cd "$(dirname "$0")/.." || exit 1
# Name the built program - Purpose: Build it first with cargo build
program="$(pwd)/../target/debug/rollback_readiness_checker"
# Define the recorder of one case - Purpose: Store arguments, output and exit code
record_case() {
    # Keep the case name - Purpose: The folder name
    name="$1"
    # Drop the name from the list - Purpose: The rest are arguments
    shift
    # Make the folder - Purpose: One per case
    mkdir -p "cases/$name"
    # Write one argument per line - Purpose: The test reads them back
    printf '%s\n' "$@" > "cases/$name/arguments.txt"
    # Run in the inputs folder - Purpose: Short relative paths
    (cd inputs && "$program" "$@" > "../cases/$name/expected_output.txt" 2>/dev/null)
    # Write the exit code - Purpose: Compared by the test
    echo "$?" > "cases/$name/expected_exit_code.txt"
}
# Fix the time of every case - Purpose: Repeatable bytes
at=2026-12-24T12:00:00Z
# Record the passing check - Purpose: Everything resolves
record_case check_provable check --previous release_old.json --current release_new.json --listing artifact_listing.json --as_of $at
# Record the text form - Purpose: For people
record_case check_provable_text check --previous release_old.json --current release_new.json --listing artifact_listing.json --as_of $at --output_format text
# Record the deleted file - Purpose: The headline failure
record_case check_missing_preprocessing check --previous release_old.json --current release_new.json --listing listing_without_scaler.json --as_of $at
# Record a changed file - Purpose: Hash differs
record_case check_changed_model check --previous release_old.json --current release_new.json --listing listing_changed_model.json --as_of $at --output_format text
# Record no snapshot - Purpose: A stated limit is not a pass
record_case check_no_snapshot check --previous release_old_no_snapshot.json --current release_new.json --listing artifact_listing.json --as_of $at --output_format text
# Record an incompatible schema - Purpose: The serving setup cannot read it
record_case check_incompatible_schema check --previous release_old.json --current release_new_other_schema.json --listing artifact_listing.json --as_of $at --output_format text
# Record the rollout findings - Purpose: Folded in check
record_case check_rollout_findings check --previous release_old.json --current release_new_bad_rollout.json --listing artifact_listing.json --as_of $at
# Record a stale listing - Purpose: Warning only
record_case check_stale_listing check --previous release_old.json --current release_new.json --listing artifact_listing.json --as_of 2027-02-01T00:00:00Z --output_format text
# Record the valid manifest - Purpose: Schema command
record_case check_schema_valid check_schema --previous release_old.json
# Record a repeated key - Purpose: Schema error with no output
record_case check_schema_repeated_key check_schema --previous repeated_key.json
# Record an unknown field - Purpose: Schema error
record_case check_schema_unknown_field check_schema --previous unknown_field.json
# Record text that is not JSON - Purpose: Unreadable input
record_case check_schema_not_json check_schema --previous not_json.txt
# Record a missing file - Purpose: Unreadable input
record_case check_schema_missing_file check_schema --previous absent.json
# Record a usage error - Purpose: Exit code two
record_case usage_error check --previous release_old.json
