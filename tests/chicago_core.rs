// Declare the shared helpers - Purpose: Reuse the sample inputs
mod common;
// Import the helpers - Purpose: Build inputs
use common::*;
// Import the listing parser - Purpose: Parse real listings
use rollback_readiness_checker::artifact_listing::artifact_listing_from_bytes;
// Import the error kinds - Purpose: Check which failure happened
use rollback_readiness_checker::error_model::{ErrorKind, error_model_exit_code};
// Import the decision - Purpose: The core under test
use rollback_readiness_checker::readiness_check::{ReadinessReport, readiness_check_evaluate};
// Import the record functions - Purpose: Check the record and its chain
use rollback_readiness_checker::readiness_record::*;
// Import the manifest parser - Purpose: Parse real manifests
use rollback_readiness_checker::release_manifest::release_manifest_from_bytes;
// Import the strict parser - Purpose: Check repeated keys
use rollback_readiness_checker::strict_json::strict_json_parse;
// Import the time functions - Purpose: Check time reading
use rollback_readiness_checker::time_stamp::{time_stamp_parse, time_stamp_write};
// Import the JSON types - Purpose: Change inputs
use serde_json::{Value, json};

// Define the noon of the sample day - Purpose: A stated time for every evaluation
const NOW: &str = "2026-12-24T12:00:00Z";

// Define a function called evaluate with the three inputs - Purpose: Run the real parsers and the real decision
fn evaluate(previous: &Value, current: Option<&Value>, listing: &Value) -> ReadinessReport {
    // Parse the previous manifest - Purpose: Real parsing
    let old = release_manifest_from_bytes(&bytes_of(previous)).expect("previous parses");
    // Parse the current manifest when given - Purpose: It is optional
    let new = current.map(|value| release_manifest_from_bytes(&bytes_of(value)).expect("current parses"));
    // Parse the listing - Purpose: Real parsing
    let found = artifact_listing_from_bytes(&bytes_of(listing)).expect("listing parses");
    // Evaluate at the stated time - Purpose: No real clock
    readiness_check_evaluate(&old, new.as_ref(), &found, time_stamp_parse(NOW).unwrap(), 7)
}

// Define a function called result_of with a report and a reference - Purpose: Read one item result
fn result_of(report: &ReadinessReport, reference: &str) -> String {
    // Find the item and copy its result - Purpose: Short assertions
    report.items.iter().find(|item| item.reference.as_deref() == Some(reference)).expect("item").result.clone()
}

// Mark the test - Purpose: The happy path
#[test]
// Define the test - Purpose: Everything present gives a provable rollback
fn everything_resolves_is_provable() {
    // Evaluate the samples - Purpose: Nothing is wrong
    let report = evaluate(&previous_manifest(), Some(&current_manifest()), &full_listing());
    // Check the decision - Purpose: It must pass
    assert_eq!(report.decision, "rollback_provable");
    // Check the item count - Purpose: Seven items of the previous release
    assert_eq!(report.items.len(), 7);
    // Check every item - Purpose: All verified
    assert!(report.items.iter().all(|item| item.result == "verified"));
    // Check compatibility - Purpose: Equal schema hashes
    assert_eq!(report.feature_schema_compatibility, "compatible");
    // Check the warnings - Purpose: None expected
    assert!(report.warnings.is_empty());
}

// Mark the test - Purpose: The headline failure
#[test]
// Define the test - Purpose: A deleted preprocessing file is named as missing
fn deleted_preprocessing_file_is_missing() {
    // Start from the full listing - Purpose: Remove one entry
    let mut listing = full_listing();
    // Remove the scaler - Purpose: Simulate the deletion
    listing["entries"].as_array_mut().unwrap().retain(|entry| entry["reference"] != "store/scaler-7.pkl");
    // Evaluate - Purpose: Find it
    let report = evaluate(&previous_manifest(), None, &listing);
    // Check the item - Purpose: Named as missing
    assert_eq!(result_of(&report, "store/scaler-7.pkl"), "missing");
    // Check the decision - Purpose: Not provable
    assert_eq!(report.decision, "rollback_not_provable");
}

// Mark the test - Purpose: Other item results
#[test]
// Define the test - Purpose: Changed, hashless and disagreeing image items are told apart
fn changed_hashless_and_disagreeing_items() {
    // Start from the full listing - Purpose: Damage two entries
    let mut listing = full_listing();
    // Change the model hash - Purpose: The file was replaced
    listing["entries"][0]["hash"] = json!(hash_of('9'));
    // Drop the configuration hash - Purpose: Nothing to compare
    listing["entries"][4].as_object_mut().unwrap().remove("hash");
    // Evaluate - Purpose: Read the results
    let report = evaluate(&previous_manifest(), None, &listing);
    // Check the model - Purpose: Changed
    assert_eq!(result_of(&report, "store/model-7.bin"), "changed");
    // Check the configuration - Purpose: Not comparable
    assert_eq!(result_of(&report, "store/config-7.json"), "hash_not_listed");
    // Build an image reference with another digest - Purpose: The manifest contradicts itself
    let reference = format!("registry/serve@{}", hash_of('2'));
    // Start from the previous manifest - Purpose: Change its image
    let mut previous = previous_manifest();
    // Set the reference - Purpose: Its digest differs from the recorded one
    previous["container_image"]["reference"] = json!(reference);
    // List that reference with the recorded digest - Purpose: Only the disagreement remains
    let mut image_listing = full_listing();
    // Replace the image entry - Purpose: Same digest, new reference
    image_listing["entries"][1] = json!({"reference": reference, "hash": hash_of('b')});
    // Check the result - Purpose: The disagreement is reported
    assert_eq!(result_of(&evaluate(&previous, None, &image_listing), &reference), "image_reference_disagrees");
}

// Mark the test - Purpose: Stated limit
#[test]
// Define the test - Purpose: A missing immutable snapshot is never a pass
fn no_immutable_snapshot_is_not_a_pass() {
    // Start from the previous manifest - Purpose: Change the snapshot
    let mut previous = previous_manifest();
    // State that there is none - Purpose: The documented form
    previous["data_snapshot"] = json!({"no_immutable_snapshot_reason": "table is overwritten nightly"});
    // Evaluate - Purpose: Read the result
    let report = evaluate(&previous, None, &full_listing());
    // Check that one item says so - Purpose: It is recorded
    assert!(report.items.iter().any(|item| item.result == "no_immutable_snapshot"));
    // Check the decision - Purpose: Not provable
    assert_eq!(report.decision, "rollback_not_provable");
}

// Mark the test - Purpose: Compatibility rules
#[test]
// Define the test - Purpose: Equal or declared schema hashes are compatible and others are not
fn feature_schema_compatibility() {
    // Start from the current manifest - Purpose: Change its schema
    let mut current = current_manifest();
    // Use a new schema hash - Purpose: Different from the previous one
    current["feature_schema"]["hash"] = json!(hash_of('3'));
    // Evaluate - Purpose: Incompatible
    let report = evaluate(&previous_manifest(), Some(&current), &full_listing());
    // Check the result - Purpose: Incompatible
    assert_eq!(report.feature_schema_compatibility, "incompatible");
    // Check the decision - Purpose: Not provable
    assert_eq!(report.decision, "rollback_not_provable");
    // Declare the old schema as accepted - Purpose: The serving setup still reads it
    current["accepted_feature_schema_hashes"] = json!([hash_of('c')]);
    // Check again - Purpose: Now compatible
    assert_eq!(evaluate(&previous_manifest(), Some(&current), &full_listing()).decision, "rollback_provable");
    // Evaluate without a current manifest - Purpose: Compatibility cannot be checked
    let without = evaluate(&previous_manifest(), None, &full_listing());
    // Check the state - Purpose: Said plainly
    assert_eq!(without.feature_schema_compatibility, "not_checked");
    // Check the warning - Purpose: A reader must notice it
    assert!(without.warnings.contains(&"feature_schema_compatibility_not_checked".to_string()));
}

// Mark the test - Purpose: Folded in rollout check
#[test]
// Define the test - Purpose: Each rollout defect has its own code
fn rollout_plan_findings() {
    // Start from the current manifest - Purpose: Add a plan
    let mut current = current_manifest();
    // A plan with three defects - Purpose: No target, wrong target, decreasing traffic
    current["rollout_plan"] = json!({"steps": [
        // Write a canary with no target - Purpose: First defect
        {"name": "canary", "traffic_percent": 5},
        // Write a wrong target - Purpose: Second defect
        {"name": "half", "traffic_percent": 50, "rollback_target": "model-6"},
        // Write less traffic - Purpose: Third defect
        {"name": "less", "traffic_percent": 10, "rollback_target": "model-7"}]});
    // Evaluate - Purpose: Read the findings
    let report = evaluate(&previous_manifest(), Some(&current), &full_listing());
    // Collect the codes and steps - Purpose: Compare exactly
    let found: Vec<(&str, &str)> = report.rollout_findings.iter().map(|f| (f.code.as_str(), f.step.as_deref().unwrap_or(""))).collect();
    // Check the list - Purpose: In plan order
    assert_eq!(found, vec![("canary_step_without_rollback_target", "canary"), ("rollback_target_not_previous_release", "half"), ("rollout_traffic_decreases", "less")]);
    // Check the decision - Purpose: Findings block the pass
    assert_eq!(report.decision, "rollback_not_provable");
    // Make the plan empty - Purpose: The fourth code
    current["rollout_plan"] = json!({"steps": []});
    // Check the code - Purpose: An empty plan is a defect
    assert_eq!(evaluate(&previous_manifest(), Some(&current), &full_listing()).rollout_findings[0].code, "rollout_plan_empty");
    // A full rollout step needs no target - Purpose: It is not a canary
    current["rollout_plan"] = json!({"steps": [{"name": "all", "traffic_percent": 100}]});
    // Check there is no finding - Purpose: Correct plan
    assert!(evaluate(&previous_manifest(), Some(&current), &full_listing()).rollout_findings.is_empty());
}

// Mark the test - Purpose: Warnings
#[test]
// Define the test - Purpose: Old, future and same release listings warn without failing
fn warnings_do_not_change_the_decision() {
    // Start from the full listing - Purpose: Age it
    let mut listing = full_listing();
    // Capture it long ago - Purpose: Older than seven days
    listing["captured_at"] = json!("2026-12-01T00:00:00Z");
    // Evaluate - Purpose: Read warnings
    let report = evaluate(&previous_manifest(), Some(&previous_manifest()), &listing);
    // Check the stale warning - Purpose: It is old
    assert!(report.warnings.contains(&"listing_is_stale".to_string()));
    // Check the same release warning - Purpose: Identifiers match
    assert!(report.warnings.contains(&"same_release_identifier".to_string()));
    // Check the decision - Purpose: Warnings never fail
    assert_eq!(report.decision, "rollback_provable");
    // Capture it in the future - Purpose: A clock or file problem
    listing["captured_at"] = json!("2027-01-01T00:00:00Z");
    // Check the warning - Purpose: Reported
    assert!(evaluate(&previous_manifest(), None, &listing).warnings.contains(&"listing_from_the_future".to_string()));
}

// Mark the test - Purpose: Manifest rules
#[test]
// Define the test - Purpose: Every broken manifest is a schema error
fn broken_manifests_are_schema_errors() {
    // List the damages - Purpose: One rule each
    let damages: Vec<fn(&mut Value)> = vec![
        // Damage the format number - Purpose: Unknown version
        |m| m["manifest_version"] = json!(2),
        // Empty the identifier - Purpose: Blank value
        |m| m["release_identifier"] = json!(""),
        // Add a field - Purpose: Unknown field
        |m| m["surprise"] = json!(1),
        // Shorten the hash - Purpose: Wrong length
        |m| m["model"]["hash"] = json!("sha256:ABC"),
        // Use capitals - Purpose: Wrong letters
        |m| m["model"]["hash"] = json!(hash_of('A')),
        // Empty the reference - Purpose: Blank value
        |m| m["model"]["reference"] = json!(""),
        // Empty the snapshot - Purpose: Neither form
        |m| m["data_snapshot"] = json!({}),
        // Add a reason - Purpose: Both forms
        |m| m["data_snapshot"]["no_immutable_snapshot_reason"] = json!("both"),
        // Copy a dependency - Purpose: Repeated name
        |m| { let copy = m["dependencies"][0].clone(); m["dependencies"].as_array_mut().unwrap().push(copy) },
        // Exceed the traffic range - Purpose: Out of range
        |m| m["rollout_plan"] = json!({"steps": [{"name": "a", "traffic_percent": 101}]}),
        // Repeat a step name - Purpose: Repeated name
        |m| m["rollout_plan"] = json!({"steps": [{"name": "a", "traffic_percent": 1}, {"name": "a", "traffic_percent": 2}]}),
        // Remove the configuration - Purpose: Missing field
        |m| { m.as_object_mut().unwrap().remove("configuration"); },
    ];
    // Try each damage - Purpose: All must be refused
    for (index, damage) in damages.iter().enumerate() {
        // Start from a good manifest - Purpose: One damage at a time
        let mut manifest = previous_manifest();
        // Apply the damage - Purpose: Break one rule
        damage(&mut manifest);
        // Parse it - Purpose: Expect failure
        let error = release_manifest_from_bytes(&bytes_of(&manifest)).err().unwrap_or_else(|| panic!("damage {index} was accepted"));
        // Check the kind - Purpose: Schema
        assert_eq!(error.kind, ErrorKind::Schema, "damage {index}");
    }
}

// Mark the test - Purpose: Listing rules
#[test]
// Define the test - Purpose: Duplicate references and bad times are refused
fn broken_listings_are_schema_errors() {
    // Start from a good listing - Purpose: Duplicate an entry
    let mut listing = full_listing();
    // Copy the first entry - Purpose: Two entries with one reference
    let copy = listing["entries"][0].clone();
    // Append the copy - Purpose: Break the rule
    listing["entries"].as_array_mut().unwrap().push(copy);
    // Check the refusal - Purpose: Schema error
    assert_eq!(artifact_listing_from_bytes(&bytes_of(&listing)).unwrap_err().kind, ErrorKind::Schema);
    // Start again - Purpose: Break the time
    let mut timed = full_listing();
    // Write an impossible date - Purpose: February has no thirtieth
    timed["captured_at"] = json!("2026-02-30T00:00:00Z");
    // Check the refusal - Purpose: Schema error
    assert_eq!(artifact_listing_from_bytes(&bytes_of(&timed)).unwrap_err().kind, ErrorKind::Schema);
}

// Mark the test - Purpose: Strict parsing
#[test]
// Define the test - Purpose: Repeated keys are schema errors and bad text is an input error
fn strict_json_rules() {
    // Parse a nested repeat - Purpose: Deep objects count too
    let repeated = strict_json_parse(br#"{"a": [{"b": 1, "b": 2}]}"#).unwrap_err();
    // Check the kind - Purpose: Schema
    assert_eq!(repeated.kind, ErrorKind::Schema);
    // Check the key is named - Purpose: Help the reader
    assert!(repeated.message.contains("\"b\""));
    // Check broken text - Purpose: Not JSON is unreadable input
    assert_eq!(strict_json_parse(b"{").unwrap_err().kind, ErrorKind::Input);
    // Check trailing text - Purpose: One document only
    assert_eq!(strict_json_parse(b"{} {}").unwrap_err().kind, ErrorKind::Input);
    // Check very deep nesting - Purpose: No stack overflow
    assert!(strict_json_parse("[".repeat(100_000).as_bytes()).is_err());
}

// Mark the test - Purpose: Time rules
#[test]
// Define the test - Purpose: Times are read and written exactly
fn time_reading_and_writing() {
    // Check the epoch - Purpose: The zero point
    assert_eq!(time_stamp_parse("1970-01-01T00:00:00Z"), Some(0));
    // Check a known value - Purpose: A leap day
    assert_eq!(time_stamp_parse("2024-02-29T00:00:00Z"), Some(1_709_164_800));
    // Check writing - Purpose: Round trip
    assert_eq!(time_stamp_write(1_709_164_800), "2024-02-29T00:00:00Z");
    // Check bad forms - Purpose: Only the one form is accepted
    for bad in ["2026-12-24", "2026-13-01T00:00:00Z", "2026-12-24T24:00:00Z", "2026-12-24T00:00:00+01:00", "+026-12-24T00:00:00Z", "2026-12-24T00:00:00é"] {
        // Expect refusal - Purpose: No guessing
        assert_eq!(time_stamp_parse(bad), None, "{bad}");
    }
}

// Mark the test - Purpose: Record and chain
#[test]
// Define the test - Purpose: The record hashes itself and links to a checked earlier record
fn record_hash_and_chain() {
    // Evaluate the samples - Purpose: A report to record
    let report = evaluate(&previous_manifest(), Some(&current_manifest()), &full_listing());
    // Name the input hashes - Purpose: Recorded as given
    let inputs = RecordInputs { previous_manifest_sha256: hash_of('4'), current_manifest_sha256: None, listing_sha256: hash_of('5') };
    // Build the first record - Purpose: No earlier one
    let first = readiness_record_build(&report, &inputs, None).unwrap();
    // Remove the stored hash - Purpose: Recompute it
    let mut body = first.clone();
    // Take the hash out - Purpose: It does not cover itself
    let stored = body.as_object_mut().unwrap().remove("record_hash").unwrap();
    // Compare - Purpose: It must match the canonical bytes
    assert_eq!(stored, json!(readiness_record_sha256(readiness_record_canonical(&body).as_bytes())));
    // Build the second record - Purpose: Chain it
    let second = readiness_record_build(&report, &inputs, Some(&bytes_of(&first))).unwrap();
    // Check the link - Purpose: It names the first
    assert_eq!(second["previous_record_hash"], first["record_hash"]);
    // Edit the first record - Purpose: Tamper with it
    let mut edited = first.clone();
    // Change the decision - Purpose: The hash no longer matches
    edited["decision"] = json!("rollback_not_provable");
    // Expect refusal - Purpose: A broken chain is not extended
    assert_eq!(readiness_record_build(&report, &inputs, Some(&bytes_of(&edited))).unwrap_err().kind, ErrorKind::Schema);
    // Check the canonical form - Purpose: Sorted keys and no spaces
    assert_eq!(readiness_record_canonical(&json!({"b": 1, "a": [true, null, "x"]})), r#"{"a":[true,null,"x"],"b":1}"#);
    // Check the known hash of nothing - Purpose: Really SHA-256
    assert_eq!(readiness_record_sha256(b""), "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    // Check the exit codes - Purpose: The documented numbers
    assert_eq!((error_model_exit_code(ErrorKind::Schema), error_model_exit_code(ErrorKind::Input), error_model_exit_code(ErrorKind::Internal)), (2, 3, 4));
}

// Mark the test - Purpose: Found while reviewing the code
#[test]
// Define the test - Purpose: A list written in place of an object is refused as the schemas say
fn positional_lists_are_not_objects() {
    // List the damages - Purpose: Each writes fields by position
    let damages: Vec<fn(&mut Value)> = vec![
        // Write the model by position - Purpose: Object as list
        |m| m["model"] = json!(["store/model-7.bin", hash_of('a')]),
        // Write a dependency by position - Purpose: Member as list
        |m| m["dependencies"] = json!([["tokenizer", "store/tokenizer-7", hash_of('1')]]),
        // Write the plan as a list - Purpose: Object as list
        |m| m["rollout_plan"] = json!([[]]),
        // Write a step by position - Purpose: Member as list
        |m| m["rollout_plan"] = json!({"steps": [["a", 5, "model-6"]]}),
    ];
    // Try each damage - Purpose: All must be refused
    for (index, damage) in damages.iter().enumerate() {
        // Start from a good manifest - Purpose: One damage at a time
        let mut manifest = previous_manifest();
        // Apply the damage - Purpose: Break the form
        damage(&mut manifest);
        // Check the refusal - Purpose: Schema error
        assert_eq!(release_manifest_from_bytes(&bytes_of(&manifest)).map(|_| ()).map_err(|e| e.kind), Err(ErrorKind::Schema), "damage {index}");
    }
    // Write a listing entry by position - Purpose: Same rule for listings
    let listing = json!({"listing_version": 1, "captured_at": "2026-12-24T00:00:00Z", "entries": [["a", hash_of('a')]]});
    // Check the refusal - Purpose: Schema error
    assert_eq!(artifact_listing_from_bytes(&bytes_of(&listing)).map(|_| ()).map_err(|e| e.kind), Err(ErrorKind::Schema));
}
