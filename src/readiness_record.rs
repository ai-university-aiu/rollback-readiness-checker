// Import the error makers - Purpose: Report a broken chain
use crate::error_model::{ErrorKind, Outcome, ToolError, error_model_schema};
// Import the report type - Purpose: The content of the record
use crate::readiness_check::ReadinessReport;
// Import the strict parser - Purpose: Read an earlier record
use crate::strict_json::strict_json_parse;
// Import the hash function - Purpose: Compute SHA-256
use sha2::{Digest, Sha256};
// Import the value builder - Purpose: Assemble the record
use serde_json::{Value, json};

// Define the input hashes - Purpose: Tie the record to the exact files read
pub struct RecordInputs {
    // Hold the previous manifest hash - Purpose: Which target was checked
    pub previous_manifest_sha256: String,
    // Hold the current manifest hash - Purpose: Absent when not given
    pub current_manifest_sha256: Option<String>,
    // Hold the listing hash - Purpose: Which listing was used
    pub listing_sha256: String,
}

// Define a function called readiness_record_canonical - Purpose: One byte form for one value
pub fn readiness_record_canonical(value: &Value) -> String {
    // Choose by the kind of value - Purpose: Only lists and objects need care
    match value {
        // Arm for a list - Purpose: Keep the order
        Value::Array(members) => format!("[{}]", members.iter().map(readiness_record_canonical).collect::<Vec<_>>().join(",")),
        // Arm for an object - Purpose: Sort the keys
        Value::Object(object) => {
            // Collect the keys - Purpose: Sort them
            let mut keys: Vec<&String> = object.keys().collect();
            // Sort them - Purpose: The order must not depend on the library
            keys.sort();
            // Join the pairs - Purpose: No extra spaces
            format!("{{{}}}", keys.iter().map(|key| format!("{}:{}", Value::from(key.as_str()), readiness_record_canonical(&object[key.as_str()]))).collect::<Vec<_>>().join(","))
        }
        // Arm for a simple value - Purpose: The library writes it one way
        simple => simple.to_string(),
    }
}

// Define a function called readiness_record_sha256 - Purpose: Write a hash in the one accepted form
pub fn readiness_record_sha256(bytes: &[u8]) -> String {
    // Hash and write as hexadecimal - Purpose: Prefix and 64 lowercase characters
    format!("sha256:{}", Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect::<String>())
}

// Define a function called readiness_record_checked_hash - Purpose: Trust an earlier record only if it still matches itself
fn readiness_record_checked_hash(bytes: &[u8]) -> Outcome<Value> {
    // Parse it strictly - Purpose: Same rules as other inputs
    let mut record = strict_json_parse(bytes)?;
    // Take out the stored hash - Purpose: It does not cover itself
    let stored = record.as_object_mut().and_then(|object| object.remove("record_hash"));
    // Recompute the hash - Purpose: From the remaining content
    let computed = Value::from(readiness_record_sha256(readiness_record_canonical(&record).as_bytes()));
    // Conditional block: not a matching record - Purpose: Never extend a broken chain
    if record["record_version"] != 1 || stored.as_ref() != Some(&computed) {
        // Refuse it - Purpose: Say why
        return Err(error_model_schema("previous record: its record_hash does not match its content"));
    }
    // Hand back the hash - Purpose: The link of the chain
    Ok(computed)
}

// Define a function called readiness_record_build - Purpose: Assemble the record and hash it
pub fn readiness_record_build(report: &ReadinessReport, inputs: &RecordInputs, previous_record: Option<&[u8]>) -> Outcome<Value> {
    // Check the earlier record when given - Purpose: The chain is optional
    let link = previous_record.map(readiness_record_checked_hash).transpose()?;
    // Turn the report into a value - Purpose: Add fields to it
    let mut record = serde_json::to_value(report).map_err(|problem| ToolError { kind: ErrorKind::Internal, message: problem.to_string() })?;
    // Add the format number - Purpose: Readers know the form
    record["record_version"] = json!(1);
    // Add the tool version - Purpose: Which rules were applied
    record["tool_version"] = json!(env!("CARGO_PKG_VERSION"));
    // Add the previous manifest hash - Purpose: Tie to the input
    record["previous_manifest_sha256"] = json!(inputs.previous_manifest_sha256);
    // Add the current manifest hash - Purpose: Tie to the input
    record["current_manifest_sha256"] = json!(inputs.current_manifest_sha256);
    // Add the listing hash - Purpose: Tie to the input
    record["listing_sha256"] = json!(inputs.listing_sha256);
    // Add the link - Purpose: Null when there is no chain
    record["previous_record_hash"] = link.unwrap_or(Value::Null);
    // Hash the record - Purpose: Made before the hash field is added
    let hash = readiness_record_sha256(readiness_record_canonical(&record).as_bytes());
    // Add the hash - Purpose: The record can be checked later
    record["record_hash"] = json!(hash);
    // Hand back the record - Purpose: Ready to write
    Ok(record)
}
