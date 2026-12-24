// Declare the shared helpers - Purpose: Reuse the sample inputs
mod common;
// Import the helpers - Purpose: Build inputs
use common::*;
// Import the property testing tools - Purpose: Try many inputs
use proptest::prelude::*;
// Import the parsers and decision - Purpose: The code under test
use rollback_readiness_checker::{artifact_listing::artifact_listing_from_bytes, readiness_check::readiness_check_evaluate, release_manifest::release_manifest_from_bytes, strict_json::strict_json_parse, time_stamp::{time_stamp_parse, time_stamp_write}};

// Define a function called decide with a listing - Purpose: Evaluate the sample manifest against it
fn decide(listing: &serde_json::Value) -> (String, Vec<String>) {
    // Parse the manifest - Purpose: Sample release
    let previous = release_manifest_from_bytes(&bytes_of(&previous_manifest())).unwrap();
    // Parse the listing - Purpose: Given by the property
    let found = artifact_listing_from_bytes(&bytes_of(listing)).unwrap();
    // Evaluate at the capture time - Purpose: No age effects
    let report = readiness_check_evaluate(&previous, None, &found, found.captured_seconds, 7);
    // Hand back decision and results - Purpose: Comparable
    (report.decision, report.items.into_iter().map(|item| item.result).collect())
}

// Declare the properties - Purpose: Each must hold for every generated input
proptest! {
    // Mark the property - Purpose: Removal is always noticed
    #[test]
    // Define it - Purpose: Removing any entry makes the rollback not provable
    fn removing_any_entry_is_noticed(index in 0usize..7) {
        // Start from the full listing - Purpose: Then remove one
        let mut listing = full_listing();
        // Remove the chosen entry - Purpose: The property input
        listing["entries"].as_array_mut().unwrap().remove(index);
        // Check the decision - Purpose: Never a pass
        prop_assert_eq!(decide(&listing).0, "rollback_not_provable");
    }

    // Mark the property - Purpose: Changes are always noticed
    #[test]
    // Define it - Purpose: Changing any listed hash makes the rollback not provable
    fn changing_any_hash_is_noticed(index in 0usize..7, hex in "[0-9]{64}") {
        // Start from the full listing - Purpose: Then change one hash
        let mut listing = full_listing();
        // Write the new hash - Purpose: The property input
        listing["entries"][index]["hash"] = serde_json::json!(format!("sha256:{hex}"));
        // Skip the unchanged case - Purpose: It must differ
        prop_assume!(listing != full_listing());
        // Check the decision - Purpose: Never a pass
        prop_assert_eq!(decide(&listing).0, "rollback_not_provable");
    }

    // Mark the property - Purpose: Order does not matter
    #[test]
    // Define it - Purpose: Any order of entries gives the same answer
    fn listing_order_does_not_matter(order in Just((0usize..7).collect::<Vec<_>>()).prop_shuffle()) {
        // Start from the full listing - Purpose: Reorder it
        let mut listing = full_listing();
        // Take the entries - Purpose: To pick from
        let entries = full_listing()["entries"].as_array().unwrap().clone();
        // Write them in the new order - Purpose: The property input
        listing["entries"] = order.iter().map(|index| entries[*index].clone()).collect::<Vec<_>>().into();
        // Compare with the original order - Purpose: Same answer
        prop_assert_eq!(decide(&listing), decide(&full_listing()));
    }

    // Mark the property - Purpose: Robustness
    #[test]
    // Define it - Purpose: No bytes crash the parsers
    fn random_bytes_never_crash(bytes in proptest::collection::vec(any::<u8>(), 0..400), text in "\\PC{0,30}") {
        // Parse as JSON - Purpose: Only no panic is required
        let _ = strict_json_parse(&bytes);
        // Parse as manifest - Purpose: Only no panic is required
        let _ = release_manifest_from_bytes(&bytes);
        // Parse as listing - Purpose: Only no panic is required
        let _ = artifact_listing_from_bytes(&bytes);
        // Parse as time - Purpose: Only no panic is required
        let _ = time_stamp_parse(&text);
    }

    // Mark the property - Purpose: Time round trip
    #[test]
    // Define it - Purpose: Writing then reading a time gives it back
    fn times_round_trip(seconds in 0i64..253_402_300_000) {
        // Check the round trip - Purpose: Exact
        prop_assert_eq!(time_stamp_parse(&time_stamp_write(seconds)), Some(seconds));
    }
}
