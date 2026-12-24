// Allow unused helpers - Purpose: Each test file uses only some of them
#![allow(dead_code)]
// Import the JSON value and builder - Purpose: Build inputs in code
use serde_json::{Value, json};

// Define a function called hash_of with a letter - Purpose: Make a well formed stand-in hash
pub fn hash_of(letter: char) -> String {
    // Repeat the letter sixty four times after the prefix - Purpose: The written form of a SHA-256 value
    format!("sha256:{}", letter.to_string().repeat(64))
}

// Define a function called previous_manifest - Purpose: A complete previous release for tests
pub fn previous_manifest() -> Value {
    // Build the manifest - Purpose: One item of every kind
    json!({"manifest_version": 1, "release_identifier": "model-7",
        // Add the model - Purpose: The weights
        "model": {"reference": "store/model-7.bin", "hash": hash_of('a')},
        // Add the image - Purpose: The runtime
        "container_image": {"reference": "registry/serve:7", "digest": hash_of('b')},
        // Add the schema - Purpose: The inputs
        "feature_schema": {"reference": "store/schema-7.json", "hash": hash_of('c')},
        // Add a preprocessing file - Purpose: A named item
        "preprocessing_artifacts": [{"name": "scaler", "reference": "store/scaler-7.pkl", "hash": hash_of('d')}],
        // Add the configuration - Purpose: The settings
        "configuration": {"reference": "store/config-7.json", "hash": hash_of('e')},
        // Add the snapshot - Purpose: The data
        "data_snapshot": {"reference": "store/data-7", "hash": hash_of('f')},
        // Add a dependency - Purpose: A named item
        "dependencies": [{"name": "tokenizer", "reference": "store/tokenizer-7", "hash": hash_of('1')}]})
}

// Define a function called current_manifest - Purpose: The release that is serving now
pub fn current_manifest() -> Value {
    // Start from the previous one - Purpose: Only the differences are written
    let mut value = previous_manifest();
    // Rename the release - Purpose: It is a newer release
    value["release_identifier"] = json!("model-8");
    // Hand back the manifest - Purpose: Tests may change it further
    value
}

// Define a function called full_listing - Purpose: A listing in which everything resolves
pub fn full_listing() -> Value {
    // Build the listing - Purpose: One entry for each item of the previous release
    json!({"listing_version": 1, "captured_at": "2026-12-24T00:00:00Z", "entries": [
        // List the model - Purpose: Present
        {"reference": "store/model-7.bin", "hash": hash_of('a')},
        // List the image - Purpose: Present
        {"reference": "registry/serve:7", "hash": hash_of('b')},
        // List the schema - Purpose: Present
        {"reference": "store/schema-7.json", "hash": hash_of('c')},
        // List the scaler - Purpose: Present
        {"reference": "store/scaler-7.pkl", "hash": hash_of('d')},
        // List the configuration - Purpose: Present
        {"reference": "store/config-7.json", "hash": hash_of('e')},
        // List the snapshot - Purpose: Present
        {"reference": "store/data-7", "hash": hash_of('f')},
        // List the tokenizer - Purpose: Present
        {"reference": "store/tokenizer-7", "hash": hash_of('1')}]})
}

// Define a function called bytes_of with a value - Purpose: Turn a test value into file bytes
pub fn bytes_of(value: &Value) -> Vec<u8> {
    // Write the JSON - Purpose: The parsers read bytes
    serde_json::to_vec(value).expect("test values are writable")
}
