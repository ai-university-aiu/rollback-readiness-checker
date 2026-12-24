// Apply the attribute below to the whole file - Purpose: These tests need the cloud feature
#![cfg(feature = "cloud_storage")]
// Import the cloud adapter - Purpose: The unit under test
use rollback_readiness_checker::cloud_storage::{CloudLocation, CloudStorage, cloud_storage_parse_location};
// Import the error kind - Purpose: Check failures
use rollback_readiness_checker::error_model::ErrorKind;
// Import the storage trait - Purpose: Call the adapter
use rollback_readiness_checker::storage_adapter::StorageAdapter;
// Import the memory store - Purpose: A stand-in for a cloud
use object_store::memory::InMemory;
// Import the shared pointer - Purpose: One store for several calls
use std::sync::Arc;

// Define a function called place - Purpose: Build an expected location
fn place(scheme: &str, container: &str, account: Option<&str>, key: &str) -> CloudLocation {
    // Build it - Purpose: Short tests
    CloudLocation { scheme: scheme.into(), container: container.into(), account: account.map(String::from), key: key.into() }
}

// Mark the test - Purpose: Address forms
#[test]
// Define the test - Purpose: The three cloud forms are read and unsafe forms are refused
fn addresses_are_parsed_or_refused() {
    // Define the reader - Purpose: Unwrap a good address
    let read = |text: &str| cloud_storage_parse_location(text).unwrap();
    // Check a local path - Purpose: Not a cloud address
    assert_eq!(read("folder/file.json"), None);
    // Check the Google form - Purpose: Bucket and key
    assert_eq!(read("gs://bucket/a/b.json"), Some(place("gs", "bucket", None, "a/b.json")));
    // Check the Amazon form - Purpose: Bucket and key
    assert_eq!(read("s3://bucket/a.json"), Some(place("s3", "bucket", None, "a.json")));
    // Check the long Azure form - Purpose: Container, account and key
    assert_eq!(read("abfss://box@name.dfs.core.windows.net/a.json"), Some(place("abfss", "box", Some("name"), "a.json")));
    // Check the short Azure form - Purpose: Account comes from the settings
    assert_eq!(read("abfss://box/a.json"), Some(place("abfss", "box", None, "a.json")));
    // Loop over bad addresses - Purpose: Each is refused
    for bad in ["gs://bucket", "gs:///a", "s3://bucket/a//b", "s3://bucket/../a", "s3://bucket/a/", "http://host/a", "abfss://box@evil.example/a", "abfss://@name.dfs.core.windows.net/a", "s3://user@bucket/a"] {
        // Check the refusal - Purpose: Input error
        assert_eq!(cloud_storage_parse_location(bad).unwrap_err().kind, ErrorKind::Input, "{bad}");
    }
}

// Mark the test - Purpose: Read and write through a stand-in store
#[test]
// Define the test - Purpose: Writing, reading, limits and comparison work through the adapter
fn memory_store_reads_writes_and_limits() {
    // Make one shared store - Purpose: Writes are visible to reads
    let memory = Arc::new(InMemory::new());
    // Make the adapter - Purpose: Every address opens the memory store
    let storage = CloudStorage { opener: Box::new(move |_| Ok(memory.clone())) };
    // Write an object - Purpose: First call
    storage.storage_adapter_write("s3://bucket/a.json", b"12345").unwrap();
    // Read it at the limit - Purpose: Allowed
    assert_eq!(storage.storage_adapter_read("s3://bucket/a.json", 5).unwrap(), b"12345");
    // Read it over the limit - Purpose: Refused
    assert_eq!(storage.storage_adapter_read("s3://bucket/a.json", 4).unwrap_err().kind, ErrorKind::Input);
    // Read a missing object - Purpose: Input error
    assert_eq!(storage.storage_adapter_read("s3://bucket/none", 4).unwrap_err().kind, ErrorKind::Input);
    // Compare equal addresses - Purpose: Protect inputs
    assert!(storage.storage_adapter_same_location("abfss://box/a", "abfss://box@name.dfs.core.windows.net/a"));
    // Compare different addresses - Purpose: Allowed output
    assert!(!storage.storage_adapter_same_location("s3://bucket/a", "gs://bucket/a"));
    // Compare a local path with a cloud address - Purpose: Never the same
    assert!(!storage.storage_adapter_same_location("a", "s3://bucket/a"));
    // Read a local file through the adapter - Purpose: Local paths still work
    assert!(storage.storage_adapter_read("Cargo.toml", 100_000).unwrap().starts_with(b"[package]"));
}

// Mark the test - Purpose: Found while reviewing the code
#[test]
// Define the test - Purpose: Object names are used exactly as written and never rewritten
fn object_names_are_not_rewritten() {
    // Make one shared store - Purpose: Inspect it afterwards
    let memory = Arc::new(InMemory::new());
    // Keep a handle - Purpose: Read the store directly
    let inside = memory.clone();
    // Make the adapter - Purpose: Every address opens the memory store
    let storage = CloudStorage { opener: Box::new(move |_| Ok(memory.clone())) };
    // Write a name with special characters - Purpose: These are often re-encoded
    storage.storage_adapter_write("s3://bucket/a%b#c[1].json", b"1").unwrap();
    // Build a runtime - Purpose: The library is asynchronous
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    // Ask the store for the exact name - Purpose: It must be there
    let exact = object_store::path::Path::parse("a%b#c[1].json").unwrap();
    // Check it - Purpose: No rewriting
    assert!(runtime.block_on(object_store::ObjectStoreExt::head(inside.as_ref(), &exact)).is_ok());
}
