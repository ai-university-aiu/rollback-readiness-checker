// Import the listing type - Purpose: What exists now
use crate::artifact_listing::ArtifactListing;
// Import the manifest type - Purpose: What each release needs
use crate::release_manifest::ReleaseManifest;
// Import the rollout check - Purpose: Add its findings to the report
use crate::rollout_lint::{RolloutFinding, rollout_lint_findings};
// Import the time writer - Purpose: Record the stated time
use crate::time_stamp::time_stamp_write;

// Define the sentence about the limit - Purpose: Every report says what was not checked
pub const READINESS_CHECK_LIMIT_STATEMENT: &str = "Existence and hashes are checked against the supplied listing, loadability is not checked.";

// Apply the attribute below to the next item - Purpose: Allow printing, copying and writing
#[derive(Debug, Clone, serde::Serialize)]
// Define the result for one item - Purpose: What was expected and what was found
pub struct ItemResult {
    // Hold the kind of item - Purpose: Model, image and so on
    pub kind: String,
    // Hold the name - Purpose: Only named lists have one
    pub name: Option<String>,
    // Hold the reference - Purpose: Absent when there is no snapshot
    pub reference: Option<String>,
    // Hold the recorded hash - Purpose: From the manifest
    pub recorded_hash: Option<String>,
    // Hold the listed hash - Purpose: From the listing
    pub listed_hash: Option<String>,
    // Hold the result - Purpose: Only verified is a pass
    pub result: String,
    // Hold the stated reason - Purpose: Why no snapshot exists
    pub reason: Option<String>,
}

// Apply the attribute below to the next item - Purpose: Allow printing, copying and writing
#[derive(Debug, Clone, serde::Serialize)]
// Define the whole report - Purpose: The answer of one evaluation
pub struct ReadinessReport {
    // Hold the decision - Purpose: Provable or not
    pub decision: String,
    // Hold the previous release name - Purpose: The rollback target
    pub previous_release_identifier: String,
    // Hold the current release name - Purpose: Absent when not given
    pub current_release_identifier: Option<String>,
    // Hold the stated time - Purpose: When the check is as of
    pub checked_at: String,
    // Hold the capture time - Purpose: How fresh the listing is
    pub listing_captured_at: String,
    // Hold the item results - Purpose: Every checked item
    pub items: Vec<ItemResult>,
    // Hold the compatibility - Purpose: Feature schema of old release against new setup
    pub feature_schema_compatibility: String,
    // Hold the rollout findings - Purpose: Defects in the plan
    pub rollout_findings: Vec<RolloutFinding>,
    // Hold the warnings - Purpose: Things to notice that do not fail
    pub warnings: Vec<String>,
    // Hold the limit sentence - Purpose: Say what was not checked
    pub limit_statement: String,
}

// Define a function called readiness_check_item - Purpose: Compare one stored item with the listing
fn readiness_check_item(kind: &str, name: Option<&str>, reference: &str, hash: &str, listing: &ArtifactListing) -> ItemResult {
    // Look up the reference - Purpose: Exact text, no rewriting
    let entry = listing.entries.get(reference);
    // Choose the result - Purpose: The first problem found
    let result = match entry {
        // Arm for no entry - Purpose: The item is gone
        None => "missing",
        // Arm for an entry without a hash - Purpose: Nothing to compare
        Some(None) => "hash_not_listed",
        // Arm for another hash - Purpose: The content differs
        Some(Some(found)) if found != hash => "changed",
        // Arm for an image reference that names another digest - Purpose: The manifest contradicts itself
        Some(Some(_)) if kind == "container_image" && reference.split_once('@').is_some_and(|(_, digest)| digest.starts_with("sha256:") && digest != hash) => "image_reference_disagrees",
        // Arm for a match - Purpose: Present and unchanged
        Some(Some(_)) => "verified",
    };
    // Build the item result - Purpose: Keep both hashes as evidence
    ItemResult { kind: kind.to_string(), name: name.map(str::to_string), reference: Some(reference.to_string()), recorded_hash: Some(hash.to_string()), listed_hash: entry.cloned().flatten(), result: result.to_string(), reason: None }
}

// Define a function called readiness_check_evaluate - Purpose: Decide whether the rollback is provable
pub fn readiness_check_evaluate(previous: &ReleaseManifest, current: Option<&ReleaseManifest>, listing: &ArtifactListing, as_of_seconds: i64, maximum_age_days: u32) -> ReadinessReport {
    // Check the model and the image - Purpose: Start the list in the documented order
    let mut items = vec![
        // Check the model - Purpose: The weights file
        readiness_check_item("model", None, &previous.model.reference, &previous.model.hash, listing),
        // Check the image - Purpose: The runtime
        readiness_check_item("container_image", None, &previous.container_image.reference, &previous.container_image.digest, listing),
        // Check the feature schema - Purpose: The inputs the model expects
        readiness_check_item("feature_schema", None, &previous.feature_schema.reference, &previous.feature_schema.hash, listing),
    ];
    // Check the preprocessing files - Purpose: Each one by name
    items.extend(previous.preprocessing_artifacts.iter().map(|item| readiness_check_item("preprocessing_artifact", Some(&item.name), &item.reference, &item.hash, listing)));
    // Check the configuration - Purpose: The settings must still exist
    items.push(readiness_check_item("configuration", None, &previous.configuration.reference, &previous.configuration.hash, listing));
    // Choose by the form of the snapshot - Purpose: A stated absence is not a pass
    items.push(match (&previous.data_snapshot.reference, &previous.data_snapshot.hash) {
        // Arm for a stored snapshot - Purpose: Check it like the rest
        (Some(reference), Some(hash)) => readiness_check_item("data_snapshot", None, reference, hash, listing),
        // Arm for no snapshot - Purpose: Record the stated limit
        _ => ItemResult { kind: "data_snapshot".to_string(), name: None, reference: None, recorded_hash: None, listed_hash: None, result: "no_immutable_snapshot".to_string(), reason: previous.data_snapshot.no_immutable_snapshot_reason.clone() },
    });
    // Check the other dependencies - Purpose: Each one by name
    items.extend(previous.dependencies.iter().map(|item| readiness_check_item("dependency", Some(&item.name), &item.reference, &item.hash, listing)));
    // Decide the compatibility - Purpose: Equal or declared schema hashes only
    let compatibility = match current {
        // Arm for no current release - Purpose: Say that it was not checked
        None => "not_checked",
        // Arm for an accepted schema - Purpose: Equal or declared
        Some(new) if new.feature_schema.hash == previous.feature_schema.hash || new.accepted_feature_schema_hashes.contains(&previous.feature_schema.hash) => "compatible",
        // Arm for any other schema - Purpose: The serving setup cannot be shown to read it
        Some(_) => "incompatible",
    };
    // Check the rollout plan - Purpose: The plan belongs to the current release
    let findings = rollout_lint_findings(current.and_then(|new| new.rollout_plan.as_ref()), &previous.release_identifier);
    // Start the warnings - Purpose: In a fixed order
    let mut warnings = Vec::new();
    // Measure the age of the listing - Purpose: Negative means captured in the future
    let age = as_of_seconds - listing.captured_seconds;
    // Conditional block: older than the limit - Purpose: Old listings may hide deletions
    if age > i64::from(maximum_age_days) * 86_400 {
        // Warn - Purpose: The reader should capture again
        warnings.push("listing_is_stale".to_string());
    }
    // Conditional block: captured later than now - Purpose: A clock or file problem
    if age < 0 {
        // Warn - Purpose: The reader should look
        warnings.push("listing_from_the_future".to_string());
    }
    // Conditional block: both manifests name one release - Purpose: Probably the wrong file
    if current.is_some_and(|new| new.release_identifier == previous.release_identifier) {
        // Warn - Purpose: The reader should look
        warnings.push("same_release_identifier".to_string());
    }
    // Conditional block: compatibility was not checked - Purpose: A pass must not hide the gap
    if current.is_none() {
        // Warn - Purpose: Say it loudly
        warnings.push("feature_schema_compatibility_not_checked".to_string());
    }
    // Decide - Purpose: Every item verified, no incompatibility and no plan defect
    let provable = items.iter().all(|item| item.result == "verified") && compatibility != "incompatible" && findings.is_empty();
    // Build the report - Purpose: Everything a reader needs
    ReadinessReport {
        // Write the decision - Purpose: One of two words
        decision: if provable { "rollback_provable" } else { "rollback_not_provable" }.to_string(),
        // Name the target - Purpose: From the previous manifest
        previous_release_identifier: previous.release_identifier.clone(),
        // Name the serving release - Purpose: When given
        current_release_identifier: current.map(|new| new.release_identifier.clone()),
        // Write the stated time - Purpose: Repeatable output
        checked_at: time_stamp_write(as_of_seconds),
        // Copy the capture time - Purpose: As written
        listing_captured_at: listing.captured_at.clone(),
        // Keep the items - Purpose: The evidence
        items,
        // Keep the compatibility - Purpose: One of three words
        feature_schema_compatibility: compatibility.to_string(),
        // Keep the plan findings - Purpose: Possibly none
        rollout_findings: findings,
        // Keep the warnings - Purpose: Possibly none
        warnings,
        // State the limit - Purpose: Always present
        limit_statement: READINESS_CHECK_LIMIT_STATEMENT.to_string(),
    }
}
