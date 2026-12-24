// Import the process command - Purpose: Run the built program
use std::process::Command;

// Mark the test - Purpose: Byte exact behaviour
#[test]
// Define the test - Purpose: Every recorded case gives the recorded bytes and exit code
fn every_conformance_case_matches() {
    // Find the cases - Purpose: One folder each
    let root = format!("{}/conformance", env!("CARGO_MANIFEST_DIR"));
    // Collect the folders - Purpose: Stable order
    let mut cases: Vec<_> = std::fs::read_dir(format!("{root}/cases")).unwrap().map(|entry| entry.unwrap().path()).collect();
    // Sort them - Purpose: Readable failures
    cases.sort();
    // Require a real suite - Purpose: An empty folder must not pass
    assert!(cases.len() >= 12, "only {} cases", cases.len());
    // Run each case - Purpose: Compare
    for case in cases {
        // Read the arguments - Purpose: One per line
        let arguments = std::fs::read_to_string(case.join("arguments.txt")).unwrap();
        // Run the program in the inputs folder - Purpose: Short relative paths
        let output = Command::new(env!("CARGO_BIN_EXE_rollback_readiness_checker")).args(arguments.lines()).current_dir(format!("{root}/inputs")).output().unwrap();
        // Read the expected code - Purpose: A number in a file
        let code: i32 = std::fs::read_to_string(case.join("expected_exit_code.txt")).unwrap().trim().parse().unwrap();
        // Compare the code - Purpose: Exact
        assert_eq!(output.status.code(), Some(code), "{}", case.display());
        // Compare the bytes - Purpose: Exact
        assert_eq!(String::from_utf8_lossy(&output.stdout), std::fs::read_to_string(case.join("expected_output.txt")).unwrap(), "{}", case.display());
    }
}
