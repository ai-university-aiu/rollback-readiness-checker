// Declare the shared helpers - Purpose: Reuse the sample inputs
mod common;
// Import the helpers - Purpose: Build inputs
use common::*;
// Import the command entry point - Purpose: The unit under test
use rollback_readiness_checker::command_line::command_line_execute;
// Import the error type - Purpose: The stand-in returns errors
use rollback_readiness_checker::error_model::{Outcome, error_model_input};
// Import the storage trait - Purpose: The boundary that is replaced
use rollback_readiness_checker::storage_adapter::StorageAdapter;
// Import the fixed clock - Purpose: The other boundary
use rollback_readiness_checker::time_stamp::{FixedClock, time_stamp_parse};
// Import the cell - Purpose: Record calls through a shared reference
use std::cell::RefCell;
// Import the map - Purpose: Hold stand-in files
use std::collections::BTreeMap;

// Define the stand-in storage - Purpose: Record every call and fail on demand
#[derive(Default)]
// Define the structure - Purpose: Files, call log and a write failure switch
struct RecordingStorage {
    // Hold the files - Purpose: Answer reads
    files: BTreeMap<String, Vec<u8>>,
    // Hold the calls - Purpose: Assert on them
    calls: RefCell<Vec<String>>,
    // Hold the switch - Purpose: Make writes fail
    write_fails: bool,
}

// Implement the storage trait - Purpose: Stand in for real storage
impl StorageAdapter for RecordingStorage {
    // Define the read - Purpose: Log it and answer from the map
    fn storage_adapter_read(&self, location: &str, limit: usize) -> Outcome<Vec<u8>> {
        // Log the call with its limit - Purpose: The limit is part of the contract
        self.calls.borrow_mut().push(format!("read {location} {limit}"));
        // Answer or fail - Purpose: A missing file is an input error
        self.files.get(location).cloned().ok_or_else(|| error_model_input("no such file"))
    }
    // Define the write - Purpose: Log it and maybe fail
    fn storage_adapter_write(&self, location: &str, _bytes: &[u8]) -> Outcome<()> {
        // Log the call - Purpose: Assert on it
        self.calls.borrow_mut().push(format!("write {location}"));
        // Fail when switched on - Purpose: Simulate a full disk
        if self.write_fails { Err(error_model_input("cannot write")) } else { Ok(()) }
    }
    // Define the comparison - Purpose: Text equality is enough here
    fn storage_adapter_same_location(&self, first: &str, second: &str) -> bool {
        // Compare the text - Purpose: Simple stand-in
        first == second
    }
}

// Define a function called sample_storage - Purpose: The three usual files
fn sample_storage() -> RecordingStorage {
    // Start empty - Purpose: Then add files
    let mut storage = RecordingStorage::default();
    // Add the previous manifest - Purpose: Named old
    storage.files.insert("old".into(), bytes_of(&previous_manifest()));
    // Add the current manifest - Purpose: Named new
    storage.files.insert("new".into(), bytes_of(&current_manifest()));
    // Add the listing - Purpose: Named list
    storage.files.insert("list".into(), bytes_of(&full_listing()));
    // Hand it back - Purpose: Tests may change it
    storage
}

// Define a function called run with storage and words - Purpose: Execute one command and capture it
fn run(storage: &RecordingStorage, words: &str) -> (i32, String, String) {
    // Build the arguments - Purpose: The program name comes first
    let arguments: Vec<String> = std::iter::once("rollback_readiness_checker").chain(words.split_whitespace()).map(String::from).collect();
    // Capture both streams - Purpose: Assert on them
    let (mut out, mut err) = (Vec::new(), Vec::new());
    // Execute at a fixed time - Purpose: No real clock
    let code = command_line_execute(&arguments, storage, &FixedClock(time_stamp_parse("2026-12-24T12:00:00Z").unwrap()), &mut out, &mut err);
    // Hand back the results - Purpose: As text
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

// Mark the test - Purpose: No writes from check
#[test]
// Define the test - Purpose: check reads three files with the right limits and writes nothing
fn check_reads_and_never_writes() {
    // Make the storage - Purpose: Good files
    let storage = sample_storage();
    // Run check - Purpose: Provable
    let (code, out, _) = run(&storage, "check --previous old --current new --listing list");
    // Check the code - Purpose: Success
    assert_eq!(code, 0);
    // Check the output - Purpose: The decision and the time from the clock
    assert!(out.contains("rollback_provable") && out.contains("2026-12-24T12:00:00Z"));
    // Check the calls - Purpose: Exact boundary use
    assert_eq!(*storage.calls.borrow(), vec!["read old 5242880", "read new 5242880", "read list 33554432"]);
}

// Mark the test - Purpose: No record from bad input
#[test]
// Define the test - Purpose: A bad listing means no write and no output
fn bad_input_writes_nothing() {
    // Make the storage - Purpose: Then break the listing
    let mut storage = sample_storage();
    // Break it - Purpose: Not JSON
    storage.files.insert("list".into(), b"not json".to_vec());
    // Run record - Purpose: Must stop
    let (code, out, err) = run(&storage, "record --previous old --listing list --output out");
    // Check the code - Purpose: Unreadable input
    assert_eq!(code, 3);
    // Check nothing was printed - Purpose: Errors go to the error stream
    assert!(out.is_empty() && err.contains("rollback_readiness_checker:"));
    // Check nothing was written - Purpose: No half answer
    assert!(!storage.calls.borrow().iter().any(|call| call.starts_with("write")));
}

// Mark the test - Purpose: Output safety
#[test]
// Define the test - Purpose: The output may not replace any input
fn output_never_replaces_an_input() {
    // Try each input - Purpose: All are protected
    for target in ["old", "new", "list", "earlier"] {
        // Make the storage - Purpose: Fresh log
        let storage = sample_storage();
        // Run record onto an input - Purpose: Must refuse
        let (code, _, _) = run(&storage, &format!("record --previous old --current new --listing list --previous_record earlier --output {target}"));
        // Check the code - Purpose: Usage error
        assert_eq!(code, 2, "{target}");
        // Check nothing happened - Purpose: Refused before reading
        assert!(storage.calls.borrow().is_empty());
    }
}

// Mark the test - Purpose: Write results
#[test]
// Define the test - Purpose: A finding still writes the record and a failed write gives three
fn record_writes_findings_and_reports_write_failure() {
    // Make the storage - Purpose: Then remove everything from the listing
    let mut storage = sample_storage();
    // Empty the listing - Purpose: Everything is missing
    storage.files.insert("list".into(), bytes_of(&serde_json::json!({"listing_version": 1, "captured_at": "2026-12-24T00:00:00Z", "entries": []})));
    // Run record - Purpose: Not provable
    assert_eq!(run(&storage, "record --previous old --listing list --output out").0, 1);
    // Check the write happened - Purpose: The record is evidence
    assert_eq!(storage.calls.borrow().last().unwrap(), "write out");
    // Make writes fail - Purpose: Second case
    storage.write_fails = true;
    // Check the code - Purpose: Cannot write
    assert_eq!(run(&storage, "record --previous old --listing list --output out").0, 3);
}

// Mark the test - Purpose: Usage and schema
#[test]
// Define the test - Purpose: Usage errors, check_schema and options behave as documented
fn usage_schema_and_options() {
    // Make the storage - Purpose: Good files
    let storage = sample_storage();
    // Check the usage errors - Purpose: All exit two
    for words in ["", "frobnicate", "check --previous old", "check --previous old --current new --listing list --as_of yesterday", "check --previous old --current new --listing list --output_format xml", "check_schema --previous old --listing list"] {
        // Expect two - Purpose: Usage
        assert_eq!(run(&storage, words).0, 2, "{words}");
    }
    // Check the schema command - Purpose: Good manifest
    let (code, out, _) = run(&storage, "check_schema --previous old");
    // Check both - Purpose: Says it is valid
    assert!(code == 0 && out.contains("\"valid\": true"));
    // Check a listing as manifest - Purpose: Schema error
    assert_eq!(run(&storage, "check_schema --previous list").0, 2);
    // Check a missing file - Purpose: Unreadable
    assert_eq!(run(&storage, "check_schema --previous absent").0, 3);
    // Run with text output and a later time - Purpose: Options take effect
    let (code, out, _) = run(&storage, "check --previous old --current new --listing list --output_format text --as_of 2026-12-30T00:00:00Z --maximum_listing_age_days 1");
    // Check the text - Purpose: Warning and limit sentence are shown
    assert!(code == 0 && out.contains("listing_is_stale") && out.contains("loadability is not checked"));
    // Check help - Purpose: Help is not an error
    assert_eq!(run(&storage, "--help").0, 0);
}

// Mark the test - Purpose: Found while reviewing the code
#[test]
// Define the test - Purpose: Text from an input file cannot control the terminal through an error message
fn error_messages_carry_no_control_characters() {
    // Make the storage - Purpose: Then add a hostile manifest
    let mut storage = sample_storage();
    // Start from a good manifest - Purpose: Add a field with an escape code
    let mut manifest = previous_manifest();
    // Add the field - Purpose: The parser names unknown fields
    manifest["\u{1b}[31mred"] = serde_json::json!(1);
    // Store it - Purpose: Read by the command
    storage.files.insert("hostile".into(), bytes_of(&manifest));
    // Run the command - Purpose: Schema error
    let (code, _, err) = run(&storage, "check_schema --previous hostile");
    // Check the code and the message - Purpose: No escape byte
    assert!(code == 2 && !err.contains('\u{1b}'), "{err:?}");
}
