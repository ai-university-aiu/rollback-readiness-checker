// Apply the attribute below to the whole file - Purpose: These tests need the cloud feature
#![cfg(feature = "cloud_storage")]
// Import the writing trait - Purpose: Feed a child program
use std::io::Write;
// Import the process tools - Purpose: Run the program, curl and openssl
use std::process::{Command, Stdio};

// Define the public development key of Azurite - Purpose: It is published by the emulator and protects nothing
const AZURITE_KEY: &str = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==";

// Define a function called enabled - Purpose: A plain test run never uses the network
fn enabled(name: &str) -> bool {
    // Read the switch - Purpose: Only the value one turns it on
    let on = std::env::var("EMULATOR_TESTS").is_ok_and(|value| value == "1");
    // Conditional block: skipped - Purpose: Say so
    if !on {
        // Print the note - Purpose: A skip is visible
        println!("SKIPPED {name}: set EMULATOR_TESTS=1 to run against the local emulator");
    }
    // Return the switch - Purpose: The test decides
    on
}

// Define a function called curl - Purpose: Send one request to a local emulator and return the status
fn curl(method: &str, url: &str, headers: &[String], body: &[u8]) -> u16 {
    // Start the arguments - Purpose: Quiet, bounded and status only
    let mut command = Command::new("curl");
    // Set the method and output - Purpose: Only the status code is needed
    command.args(["-s", "-m", "30", "-o", "/dev/null", "-w", "%{http_code}", "-X", method, "--data-binary", "@-", url]);
    // Loop over the headers - Purpose: Add each one
    for header in headers {
        // Add it - Purpose: Signing and types
        command.args(["-H", header]);
    }
    // Start the program - Purpose: Feed the body
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("curl is needed for emulator tests");
    // Write the body - Purpose: Then close the input
    child.stdin.take().unwrap().write_all(body).unwrap();
    // Read the status - Purpose: Zero when the emulator does not answer
    String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).trim().parse().unwrap_or(0)
}

// Define a function called azure_container - Purpose: Create a container in Azurite with a signed request
fn azure_container(name: &str) -> u16 {
    // Name the date - Purpose: The signature covers it
    let date = String::from_utf8(Command::new("date").args(["-u", "+%a, %d %b %Y %H:%M:%S GMT"]).env("LC_ALL", "C").output().unwrap().stdout).unwrap().trim().to_string();
    // Write the text to sign - Purpose: The documented shared key layout
    let text = format!("PUT\n\n\n\n\napplication/octet-stream\n\n\n\n\n\n\nx-ms-date:{date}\nx-ms-version:2021-08-06\n/devstoreaccount1/devstoreaccount1/{name}\nrestype:container");
    // Sign it with openssl - Purpose: No extra library
    let script = "openssl dgst -sha256 -mac HMAC -macopt hexkey:$(printf %s \"$KEY\" | base64 -d | od -An -tx1 | tr -d ' \\n') -binary | base64";
    // Start the signer - Purpose: The key is passed in the environment
    let mut child = Command::new("sh").args(["-c", script]).env("KEY", AZURITE_KEY).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    // Send the text - Purpose: Then close the input
    child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    // Read the signature - Purpose: Base sixty four text
    let signature = String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap().trim().to_string();
    // Send the request - Purpose: Create the container
    curl("PUT", &format!("http://127.0.0.1:10000/devstoreaccount1/{name}?restype=container"), &[format!("x-ms-date: {date}"), "x-ms-version: 2021-08-06".into(), "Content-Type: application/octet-stream".into(), "Content-Length: 0".into(), format!("Authorization: SharedKey devstoreaccount1:{signature}")], b"")
}

// Define a function called program - Purpose: Run the built program against the emulators
fn program(words: &[&str]) -> (i32, String, String) {
    // Run it with emulator settings and dummy credentials only - Purpose: Never a real cloud
    let output = Command::new(env!("CARGO_BIN_EXE_rollback_readiness_checker")).args(words)
        // Point Google at its emulator - Purpose: Local only
        .env("STORAGE_EMULATOR_HOST", "127.0.0.1:4443")
        // Point Amazon and Azure at theirs - Purpose: Dummy values only
        .envs([("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "dummy"), ("AWS_SECRET_ACCESS_KEY", "dummy"), ("AZURE_STORAGE_USE_EMULATOR", "true"), ("NO_PROXY", "127.0.0.1")])
        // Run and collect - Purpose: Wait for the end
        .output().unwrap();
    // Return code and both streams - Purpose: Assert on them
    (output.status.code().unwrap_or(-1), String::from_utf8_lossy(&output.stdout).into(), String::from_utf8_lossy(&output.stderr).into())
}

// Define a function called inputs - Purpose: The sample files that are uploaded
fn inputs() -> [(&'static str, Vec<u8>); 3] {
    // Read the three samples - Purpose: The same files as the conformance suite
    ["release_old.json", "release_new.json", "artifact_listing.json"].map(|name| (name, std::fs::read(format!("{}/conformance/inputs/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()))
}

// Define a function called exercise - Purpose: Check, record, chain and missing object for one platform
fn exercise(base: &str, writes_work: bool) {
    // Build the addresses - Purpose: One folder of the bucket
    let [old, new, list, record, chained] = ["release_old.json", "release_new.json", "artifact_listing.json", "record.json", "chained.json"].map(|name| format!("{base}/{name}"));
    // Run check on cloud inputs - Purpose: Reading works
    let (code, out, err) = program(&["check", "--previous", &old, "--current", &new, "--listing", &list, "--as_of", "2026-12-24T12:00:00Z"]);
    // Check the result - Purpose: Provable
    assert!(code == 0 && out.contains("rollback_provable"), "{code} {err}");
    // Read a missing object - Purpose: Exit code three
    assert_eq!(program(&["check_schema", "--previous", &format!("{base}/absent.json")]).0, 3);
    // Write a record - Purpose: Writing
    let (code, _, err) = program(&["record", "--previous", &old, "--listing", &list, "--output", &record]);
    // Conditional block: the emulator refuses uploads - Purpose: A known emulator limit
    if !writes_work {
        // Check the honest failure - Purpose: Never a false success
        assert_eq!(code, 3, "{err}");
        // Stop here - Purpose: Nothing to chain
        return;
    }
    // Check the write - Purpose: Success
    assert_eq!(code, 0, "{err}");
    // Chain a second record to it - Purpose: Read back what was written
    let (code, _, err) = program(&["record", "--previous", &old, "--listing", &list, "--previous_record", &record, "--output", &chained]);
    // Check the chain - Purpose: The stored record verifies
    assert_eq!(code, 0, "{err}");
}

// Mark the test - Purpose: Amazon emulator
#[test]
// Define the test - Purpose: moto
fn amazon_emulator() {
    // Conditional block: skipped - Purpose: No network by default
    if !enabled("amazon_emulator") {
        // Leave - Purpose: Nothing to do
        return;
    }
    // Name a unique bucket - Purpose: No clash with other tools
    let bucket = format!("rollback-readiness-checker-{}", std::process::id());
    // Create it - Purpose: moto accepts unsigned requests
    assert_eq!(curl("PUT", &format!("http://127.0.0.1:5001/{bucket}"), &[], b""), 200);
    // Upload the samples - Purpose: Seed the bucket
    for (name, bytes) in inputs() {
        // Upload one - Purpose: Plain put
        assert_eq!(curl("PUT", &format!("http://127.0.0.1:5001/{bucket}/{name}"), &["Content-Type: application/json".into()], &bytes), 200);
    }
    // Run the commands - Purpose: Reads and writes
    exercise(&format!("s3://{bucket}"), true);
}

// Mark the test - Purpose: Google emulator
#[test]
// Define the test - Purpose: fake-gcs-server
fn google_emulator() {
    // Conditional block: skipped - Purpose: No network by default
    if !enabled("google_emulator") {
        // Leave - Purpose: Nothing to do
        return;
    }
    // Name a unique bucket - Purpose: No clash with other tools
    let bucket = format!("rollback-readiness-checker-{}", std::process::id());
    // Create it - Purpose: The JSON interface
    assert_eq!(curl("POST", "http://127.0.0.1:4443/storage/v1/b?project=test", &["Content-Type: application/json".into()], format!("{{\"name\":\"{bucket}\"}}").as_bytes()), 200);
    // Upload the samples - Purpose: Seed the bucket
    for (name, bytes) in inputs() {
        // Upload one - Purpose: The media upload
        assert_eq!(curl("POST", &format!("http://127.0.0.1:4443/upload/storage/v1/b/{bucket}/o?uploadType=media&name={name}"), &["Content-Type: application/json".into()], &bytes), 200);
    }
    // Run the reads - Purpose: This emulator refuses the upload the adapter sends
    exercise(&format!("gs://{bucket}"), false);
}

// Mark the test - Purpose: Azure emulator
#[test]
// Define the test - Purpose: Azurite
fn azure_emulator() {
    // Conditional block: skipped - Purpose: No network by default
    if !enabled("azure_emulator") {
        // Leave - Purpose: Nothing to do
        return;
    }
    // Name a unique container - Purpose: No clash with other tools
    let container = format!("rollback-readiness-checker-{}", std::process::id());
    // Create it - Purpose: A signed request
    assert_eq!(azure_container(&container), 201);
    // Make the adapter environment - Purpose: Upload through the program's own library
    let store = object_store::azure::MicrosoftAzureBuilder::new().with_use_emulator(true).with_container_name(&container).build().unwrap();
    // Start a runtime - Purpose: The library is asynchronous
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    // Upload the samples - Purpose: Seed the container
    for (name, bytes) in inputs() {
        // Upload one - Purpose: Plain put
        runtime.block_on(object_store::ObjectStoreExt::put(&store, &object_store::path::Path::from(name), bytes.into())).unwrap();
    }
    // Run the commands - Purpose: Reads and writes
    exercise(&format!("abfss://{container}"), true);
}
