// Declare the shared helpers - Purpose: Reuse the sample inputs
mod common;
// Import the helpers - Purpose: Build inputs
use common::*;
// Import the local storage - Purpose: Test it on real files
use rollback_readiness_checker::storage_adapter::{LocalStorage, StorageAdapter};
// Import the command entry and clock - Purpose: Produce real outputs
use rollback_readiness_checker::{command_line::command_line_execute, error_model::ErrorKind, time_stamp::FixedClock};
// Import the JSON value - Purpose: Read schemas and outputs
use serde_json::Value;

// Define a function called folder with a name - Purpose: A fresh temporary folder for one test
fn folder(name: &str) -> std::path::PathBuf {
    // Name the folder - Purpose: Unique per test and process
    let path = std::env::temp_dir().join(format!("rollback_readiness_checker_{name}_{}", std::process::id()));
    // Remove leftovers - Purpose: Start clean
    let _ = std::fs::remove_dir_all(&path);
    // Create it - Purpose: Ready for files
    std::fs::create_dir_all(&path).unwrap();
    // Hand it back - Purpose: The test writes into it
    path
}

// Mark the test - Purpose: Local storage behaviour
#[test]
// Define the test - Purpose: Reading has a limit, writing is whole and aliases are recognised
fn local_storage_reads_writes_and_compares() {
    // Make the folder - Purpose: Real files
    let root = folder("storage");
    // Name a file - Purpose: Write then read
    let file = root.join("a.json").to_str().unwrap().to_string();
    // Write it - Purpose: First write
    LocalStorage.storage_adapter_write(&file, b"12345").unwrap();
    // Read it at the limit - Purpose: Exactly allowed
    assert_eq!(LocalStorage.storage_adapter_read(&file, 5).unwrap(), b"12345");
    // Read it over the limit - Purpose: Refused
    assert_eq!(LocalStorage.storage_adapter_read(&file, 4).unwrap_err().kind, ErrorKind::Input);
    // Replace it - Purpose: Overwriting a plain output is allowed
    LocalStorage.storage_adapter_write(&file, b"6").unwrap();
    // Check the new content - Purpose: Replaced
    assert_eq!(std::fs::read(&file).unwrap(), b"6");
    // Check no temporary file remains - Purpose: Clean folder
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
    // Spell the same file differently - Purpose: An alias
    let alias = format!("{}/./a.json", root.display());
    // Check they are the same - Purpose: Protect inputs
    assert!(LocalStorage.storage_adapter_same_location(&file, &alias));
    // Name another file - Purpose: Not yet existing
    let other = root.join("b.json").to_str().unwrap().to_string();
    // Check they differ - Purpose: Allowed output
    assert!(!LocalStorage.storage_adapter_same_location(&file, &other));
    // Make a hard link - Purpose: Another name for the same file
    std::fs::hard_link(&file, &other).unwrap();
    // Check they are the same - Purpose: Protect inputs
    assert!(LocalStorage.storage_adapter_same_location(&file, &other));
    // Read a missing file - Purpose: Input error
    assert_eq!(LocalStorage.storage_adapter_read("/nonexistent/x", 10).unwrap_err().kind, ErrorKind::Input);
    // Write into a missing folder - Purpose: Input error
    assert_eq!(LocalStorage.storage_adapter_write("/nonexistent/x", b"1").unwrap_err().kind, ErrorKind::Input);
    // Read a cloud address in this adapter - Purpose: It needs the optional feature
    assert!(LocalStorage.storage_adapter_read("s3://bucket/key", 10).unwrap_err().message.contains("cloud_storage"));
    // Clean up - Purpose: Leave nothing
    std::fs::remove_dir_all(&root).unwrap();
}

// Define a function called assert_valid with a schema name and a value - Purpose: Check a document against a published schema
fn assert_valid(schema: &str, value: &Value) {
    // Read the schema - Purpose: The published file
    let text = std::fs::read_to_string(format!("{}/schemas/{schema}.schema.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
    // Compile it - Purpose: A broken schema fails here
    let checker = jsonschema::validator_for(&serde_json::from_str::<Value>(&text).unwrap()).unwrap();
    // Validate - Purpose: Show the first problem
    checker.validate(value).unwrap_or_else(|problem| panic!("{schema}: {problem}"));
}

// Mark the test - Purpose: Published schemas
#[test]
// Define the test - Purpose: Sample inputs and real outputs satisfy the schemas
fn samples_and_outputs_satisfy_the_schemas() {
    // Check the manifest - Purpose: Input schema
    assert_valid("release_manifest", &previous_manifest());
    // Check the listing - Purpose: Input schema
    assert_valid("artifact_listing", &full_listing());
    // Make the folder - Purpose: Real files
    let root = folder("schemas");
    // Write a manifest with every optional part - Purpose: Exercise the schema
    let mut current = current_manifest();
    // Add optional parts - Purpose: A plan and accepted hashes
    current["rollout_plan"] = serde_json::json!({"steps": [{"name": "canary", "traffic_percent": 5}]});
    // Add the accepted list - Purpose: Optional field
    current["accepted_feature_schema_hashes"] = serde_json::json!([hash_of('c')]);
    // Check it - Purpose: Input schema
    assert_valid("release_manifest", &current);
    // Write the inputs - Purpose: The command reads files
    for (name, value) in [("old", previous_manifest()), ("new", current), ("list", full_listing())] {
        // Write one - Purpose: As JSON
        std::fs::write(root.join(name), bytes_of(&value)).unwrap();
    }
    // Define the runner - Purpose: Execute in the folder
    let run = |words: &[&str]| {
        // Build the arguments - Purpose: Absolute paths
        let arguments: Vec<String> = std::iter::once("rollback_readiness_checker".to_string()).chain(words.iter().map(|word| if ["old", "new", "list", "evidence"].contains(word) { root.join(word).display().to_string() } else { word.to_string() })).collect();
        // Capture output - Purpose: Read the report
        let (mut out, mut err) = (Vec::new(), Vec::new());
        // Execute - Purpose: Real storage
        let code = command_line_execute(&arguments, &LocalStorage, &FixedClock(1_798_113_600), &mut out, &mut err);
        // Hand back - Purpose: Code and output
        (code, out)
    };
    // Run check - Purpose: A rollout finding
    let (code, out) = run(&["check", "--previous", "old", "--current", "new", "--listing", "list"]);
    // Check the code - Purpose: A finding
    assert_eq!(code, 1);
    // Check the report - Purpose: Output schema
    assert_valid("readiness_report", &serde_json::from_slice(&out).unwrap());
    // Run record - Purpose: Write a record
    assert_eq!(run(&["record", "--previous", "old", "--listing", "list", "--output", "evidence"]).0, 0);
    // Check the record - Purpose: Record schema
    assert_valid("readiness_record", &serde_json::from_slice(&std::fs::read(root.join("evidence")).unwrap()).unwrap());
    // Clean up - Purpose: Leave nothing
    std::fs::remove_dir_all(&root).unwrap();
}

// Apply the attribute below to the next item - Purpose: Links and devices as on Unix
#[cfg(unix)]
// Mark the test - Purpose: Found while reviewing the code
#[test]
// Define the test - Purpose: The output never replaces a link, a device or a folder
fn output_refuses_links_devices_and_folders() {
    // Make the folder - Purpose: Real files
    let root = folder("special");
    // Name a link to a device - Purpose: As /dev/stdout is a link
    let link = root.join("link");
    // Make it - Purpose: Points at the null device
    std::os::unix::fs::symlink("/dev/null", &link).unwrap();
    // Try to write to it - Purpose: Must be refused
    assert!(LocalStorage.storage_adapter_write(link.to_str().unwrap(), b"1").is_err());
    // Check the link survived - Purpose: Not replaced
    assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
    // Try to write to a folder - Purpose: Must be refused
    assert!(LocalStorage.storage_adapter_write(root.to_str().unwrap(), b"1").is_err());
    // Clean up - Purpose: Leave nothing
    std::fs::remove_dir_all(&root).unwrap();
}
