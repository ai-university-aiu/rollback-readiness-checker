// Import the error makers - Purpose: Report schema failures
use crate::error_model::{Outcome, error_model_schema};
// Import the hash form check - Purpose: One written form everywhere
use crate::release_manifest::release_manifest_is_hash;
// Import the strict parser - Purpose: Refuse repeated keys
use crate::strict_json::{strict_json_is_positional, strict_json_parse};
// Import the time reader - Purpose: Check the capture time
use crate::time_stamp::time_stamp_parse;
// Import the reading trait - Purpose: Turn JSON into typed values
use serde::Deserialize;
// Import the map - Purpose: Find entries by reference
use std::collections::BTreeMap;

// Define the entry limit - Purpose: Bound the work
pub const ARTIFACT_LISTING_MAXIMUM_ENTRIES: usize = 200_000;

// Apply the attribute below to the next item - Purpose: Read it from JSON
#[derive(Deserialize)]
// Apply the attribute below to the next item - Purpose: A misspelled field is never ignored
#[serde(deny_unknown_fields)]
// Define one written entry - Purpose: The file form
struct WrittenEntry {
    // Hold the reference - Purpose: What exists
    reference: String,
    // Hold the hash - Purpose: What it contains, when known
    hash: Option<String>,
}

// Apply the attribute below to the next item - Purpose: Read it from JSON
#[derive(Deserialize)]
// Apply the attribute below to the next item - Purpose: A misspelled field is never ignored
#[serde(deny_unknown_fields)]
// Define the written listing - Purpose: The file form
struct WrittenListing {
    // Hold the format number - Purpose: Only one is known
    listing_version: u64,
    // Hold the capture time - Purpose: Judge how old it is
    captured_at: String,
    // Hold the entries - Purpose: What is stored
    entries: Vec<WrittenEntry>,
}

// Apply the attribute below to the next item - Purpose: Allow printing and copying
#[derive(Debug, Clone)]
// Define the usable listing - Purpose: Lookup by reference
pub struct ArtifactListing {
    // Hold the capture time as written - Purpose: Copied into reports
    pub captured_at: String,
    // Hold the capture time in seconds - Purpose: Compute the age
    pub captured_seconds: i64,
    // Hold the entries - Purpose: Reference to optional hash
    pub entries: BTreeMap<String, Option<String>>,
}

// Define a function called artifact_listing_from_bytes - Purpose: Read and check one listing
pub fn artifact_listing_from_bytes(bytes: &[u8]) -> Outcome<ArtifactListing> {
    // Define the failure maker - Purpose: Every message names the listing
    let refuse = |problem: String| error_model_schema(&format!("artifact listing: {problem}"));
    // Parse strictly - Purpose: Repeated keys and bad text stop here
    let value = strict_json_parse(bytes)?;
    // Conditional block: a list stands where an object belongs - Purpose: Fields are named, never positional
    if !value.is_object() || strict_json_is_positional(&value, "") {
        // Refuse it - Purpose: Say what is wrong
        return Err(refuse("a list stands where an object belongs".to_string()));
    }
    // Turn it into the typed form - Purpose: Unknown and missing fields are schema errors
    let written: WrittenListing = serde_json::from_value(value).map_err(|problem| refuse(problem.to_string()))?;
    // Conditional block: unknown format or too many entries - Purpose: Stay inside what is defined
    if written.listing_version != 1 || written.entries.len() > ARTIFACT_LISTING_MAXIMUM_ENTRIES {
        // Refuse it - Purpose: Say what is accepted
        return Err(refuse(format!("listing_version must be 1 with at most {ARTIFACT_LISTING_MAXIMUM_ENTRIES} entries")));
    }
    // Read the capture time - Purpose: It must be a real time
    let captured_seconds = time_stamp_parse(&written.captured_at).ok_or_else(|| refuse("captured_at must be written as YYYY-MM-DDTHH:MM:SSZ".to_string()))?;
    // Start the map - Purpose: Fill it entry by entry
    let mut entries = BTreeMap::new();
    // Loop over the entries - Purpose: Check each one
    for entry in written.entries {
        // Conditional block: empty reference or badly written hash - Purpose: It could never match
        if entry.reference.trim().is_empty() || entry.hash.as_deref().is_some_and(|hash| !release_manifest_is_hash(hash)) {
            // Refuse it - Purpose: Show the entry
            return Err(refuse(format!("entry {:?} has an empty reference or a badly written hash", entry.reference)));
        }
        // Conditional block: the reference repeats - Purpose: Two answers for one item cannot both be true
        if entries.insert(entry.reference.clone(), entry.hash).is_some() {
            // Refuse it - Purpose: Name the repeat
            return Err(refuse(format!("the reference {:?} appears twice", entry.reference)));
        }
    }
    // Hand back the listing - Purpose: It is safe to use
    Ok(ArtifactListing { captured_at: written.captured_at, captured_seconds, entries })
}
