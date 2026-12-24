// Import the error makers - Purpose: Report schema failures
use crate::error_model::{Outcome, error_model_schema};
// Import the strict parser - Purpose: Refuse repeated keys
use crate::strict_json::{strict_json_is_positional, strict_json_parse};
// Import the reading trait - Purpose: Turn JSON into typed values
use serde::Deserialize;
// Import the set - Purpose: Find repeated names
use std::collections::BTreeSet;

// Apply the attribute below to the next item - Purpose: Read it from JSON and refuse unknown fields
#[derive(Debug, Clone, Deserialize)]
// Apply the attribute below to the next item - Purpose: A misspelled field is never ignored
#[serde(deny_unknown_fields)]
// Define a stored item with a hash - Purpose: Model, feature schema and configuration
pub struct HashedReference {
    // Hold the reference - Purpose: Where the item lives
    pub reference: String,
    // Hold the hash - Purpose: What it must contain
    pub hash: String,
}

// Apply the attribute below to the next item - Purpose: Read it from JSON
#[derive(Debug, Clone, Deserialize)]
// Apply the attribute below to the next item - Purpose: A misspelled field is never ignored
#[serde(deny_unknown_fields)]
// Define the container image - Purpose: The packaged runtime
pub struct ContainerImage {
    // Hold the reference - Purpose: The image name
    pub reference: String,
    // Hold the digest - Purpose: The exact image content
    pub digest: String,
}

// Apply the attribute below to the next item - Purpose: Read it from JSON
#[derive(Debug, Clone, Deserialize)]
// Apply the attribute below to the next item - Purpose: A misspelled field is never ignored
#[serde(deny_unknown_fields)]
// Define a named stored item - Purpose: Preprocessing artifacts and other dependencies
pub struct NamedReference {
    // Hold the name - Purpose: Tell items apart
    pub name: String,
    // Hold the reference - Purpose: Where the item lives
    pub reference: String,
    // Hold the hash - Purpose: What it must contain
    pub hash: String,
}

// Apply the attribute below to the next item - Purpose: Read it from JSON
#[derive(Debug, Clone, Deserialize)]
// Apply the attribute below to the next item - Purpose: A misspelled field is never ignored
#[serde(deny_unknown_fields)]
// Define the data snapshot - Purpose: Either a stored snapshot or a stated reason for none
pub struct DataSnapshot {
    // Hold the reference - Purpose: Where the snapshot lives
    pub reference: Option<String>,
    // Hold the hash - Purpose: What it must contain
    pub hash: Option<String>,
    // Hold the reason - Purpose: Why no immutable copy exists
    pub no_immutable_snapshot_reason: Option<String>,
}

// Apply the attribute below to the next item - Purpose: Read it from JSON
#[derive(Debug, Clone, Deserialize)]
// Apply the attribute below to the next item - Purpose: A misspelled field is never ignored
#[serde(deny_unknown_fields)]
// Define one rollout step - Purpose: A share of traffic and where to go back to
pub struct RolloutStep {
    // Hold the name - Purpose: Point at the step in findings
    pub name: String,
    // Hold the traffic share - Purpose: From zero to one hundred
    pub traffic_percent: f64,
    // Hold the rollback target - Purpose: The release to return to
    pub rollback_target: Option<String>,
}

// Apply the attribute below to the next item - Purpose: Read it from JSON
#[derive(Debug, Clone, Deserialize)]
// Apply the attribute below to the next item - Purpose: A misspelled field is never ignored
#[serde(deny_unknown_fields)]
// Define the rollout plan - Purpose: The steps in order
pub struct RolloutPlan {
    // Hold the steps - Purpose: Checked in order
    pub steps: Vec<RolloutStep>,
}

// Apply the attribute below to the next item - Purpose: Read it from JSON
#[derive(Debug, Clone, Deserialize)]
// Apply the attribute below to the next item - Purpose: A misspelled field is never ignored
#[serde(deny_unknown_fields)]
// Define one release manifest - Purpose: Everything one release needs
pub struct ReleaseManifest {
    // Hold the format number - Purpose: Only one is known
    pub manifest_version: u64,
    // Hold the release name - Purpose: Name the rollback target
    pub release_identifier: String,
    // Hold the model - Purpose: The weights file
    pub model: HashedReference,
    // Hold the image - Purpose: The runtime
    pub container_image: ContainerImage,
    // Hold the feature schema - Purpose: The inputs the model expects
    pub feature_schema: HashedReference,
    // Hold the preprocessing files - Purpose: Often the forgotten part
    pub preprocessing_artifacts: Vec<NamedReference>,
    // Hold the configuration - Purpose: The settings
    pub configuration: HashedReference,
    // Hold the data snapshot - Purpose: The data the release relies on
    pub data_snapshot: DataSnapshot,
    // Hold the other needs - Purpose: Anything else
    pub dependencies: Vec<NamedReference>,
    // Apply the attribute below to the next item - Purpose: The list may be left out
    #[serde(default)]
    // Hold the other accepted schemas - Purpose: Compatibility beyond equality
    pub accepted_feature_schema_hashes: Vec<String>,
    // Hold the rollout plan - Purpose: Optional plan to check
    pub rollout_plan: Option<RolloutPlan>,
}

// Define a function called release_manifest_is_hash - Purpose: Accept one written form of a hash
pub fn release_manifest_is_hash(text: &str) -> bool {
    // Check the prefix, the length and the lowercase digits - Purpose: Comparison is by text
    text.strip_prefix("sha256:").is_some_and(|digits| digits.len() == 64 && digits.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
}

// Define a function called release_manifest_check - Purpose: Apply the rules that types cannot express
fn release_manifest_check(manifest: &ReleaseManifest) -> Result<(), String> {
    // Conditional block: unknown format - Purpose: Do not guess at other formats
    if manifest.manifest_version != 1 {
        // Refuse it - Purpose: Say what is accepted
        return Err("manifest_version must be 1".to_string());
    }
    // Gather the texts that may not be empty - Purpose: An empty name or reference means nothing
    let mut texts = vec![&manifest.release_identifier, &manifest.model.reference, &manifest.container_image.reference, &manifest.feature_schema.reference, &manifest.configuration.reference];
    // Gather the hashes - Purpose: All have one written form
    let mut hashes = vec![&manifest.model.hash, &manifest.container_image.digest, &manifest.feature_schema.hash, &manifest.configuration.hash];
    // Add the accepted schema hashes - Purpose: Same written form
    hashes.extend(&manifest.accepted_feature_schema_hashes);
    // Loop over both named lists - Purpose: Same rules for each
    for list in [&manifest.preprocessing_artifacts, &manifest.dependencies] {
        // Start the set of names - Purpose: Find repeats inside one list
        let mut names = BTreeSet::new();
        // Loop over the items - Purpose: Check each one
        for item in list {
            // Keep the texts - Purpose: Checked below
            texts.extend([&item.name, &item.reference]);
            // Keep the hash - Purpose: Checked below
            hashes.push(&item.hash);
            // Conditional block: the name repeats - Purpose: Findings must point at one item
            if !names.insert(&item.name) {
                // Refuse it - Purpose: Name the repeat
                return Err(format!("the name {:?} appears twice", item.name));
            }
        }
    }
    // Choose by the form of the snapshot - Purpose: Exactly one of the two forms
    match (&manifest.data_snapshot.reference, &manifest.data_snapshot.hash, &manifest.data_snapshot.no_immutable_snapshot_reason) {
        // Arm for a stored snapshot - Purpose: Check it like other items
        (Some(reference), Some(hash), None) => {
            // Keep the reference - Purpose: May not be empty
            texts.push(reference);
            // Keep the hash - Purpose: Same written form
            hashes.push(hash);
        }
        // Arm for a stated reason - Purpose: The reason may not be empty
        (None, None, Some(reason)) => texts.push(reason),
        // Arm for anything else - Purpose: Unclear intent
        _ => return Err("data_snapshot needs either reference and hash, or only no_immutable_snapshot_reason".to_string()),
    }
    // Conditional block: a rollout plan is present - Purpose: Check its values
    if let Some(plan) = &manifest.rollout_plan {
        // Start the set of step names - Purpose: Find repeats
        let mut names = BTreeSet::new();
        // Loop over the steps - Purpose: Check each one
        for step in &plan.steps {
            // Keep the name - Purpose: May not be empty
            texts.push(&step.name);
            // Conditional block: the share is out of range or the name repeats - Purpose: The plan must be readable
            if !(0.0..=100.0).contains(&step.traffic_percent) || !names.insert(&step.name) {
                // Refuse it - Purpose: Name the step
                return Err(format!("rollout step {:?} repeats a name or has traffic_percent outside 0 to 100", step.name));
            }
        }
    }
    // Conditional block: an empty text - Purpose: Refuse blank values
    if texts.iter().any(|text| text.trim().is_empty()) {
        // Refuse it - Purpose: Say what is wrong
        return Err("a name, reference, reason or release_identifier is empty".to_string());
    }
    // Conditional block: a badly written hash - Purpose: A wrong form could never match
    if let Some(bad) = hashes.iter().find(|hash| !release_manifest_is_hash(hash)) {
        // Refuse it - Purpose: Show the value
        return Err(format!("{bad:?} is not sha256: followed by 64 lowercase hexadecimal characters"));
    }
    // Report success - Purpose: All rules hold
    Ok(())
}

// Define a function called release_manifest_from_bytes - Purpose: Read and check one manifest
pub fn release_manifest_from_bytes(bytes: &[u8]) -> Outcome<ReleaseManifest> {
    // Parse strictly - Purpose: Repeated keys and bad text stop here
    let value = strict_json_parse(bytes)?;
    // Conditional block: a list stands where an object belongs - Purpose: Fields are named, never positional
    if !value.is_object() || strict_json_is_positional(&value, "") {
        // Refuse it - Purpose: Say what is wrong
        return Err(error_model_schema("release manifest: a list stands where an object belongs"));
    }
    // Turn it into the typed form - Purpose: Unknown and missing fields are schema errors
    let manifest: ReleaseManifest = serde_json::from_value(value).map_err(|problem| error_model_schema(&format!("release manifest: {problem}")))?;
    // Apply the other rules - Purpose: Report the first broken one
    release_manifest_check(&manifest).map_err(|problem| error_model_schema(&format!("release manifest: {problem}")))?;
    // Hand back the manifest - Purpose: It is safe to use
    Ok(manifest)
}
