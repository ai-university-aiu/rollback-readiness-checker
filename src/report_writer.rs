// Import the report type - Purpose: The thing being written
use crate::readiness_check::ReadinessReport;
// Import the value type - Purpose: Write any document
use serde_json::{Map, Value};

// Define a function called report_writer_sorted - Purpose: The same key order in every build
fn report_writer_sorted(value: &Value) -> Value {
    // Choose by the kind of value - Purpose: Only lists and objects need care
    match value {
        // Arm for a list - Purpose: Sort inside each member
        Value::Array(members) => Value::Array(members.iter().map(report_writer_sorted).collect()),
        // Arm for an object - Purpose: Insert the keys in sorted order
        Value::Object(object) => {
            // Collect the keys - Purpose: Sort them
            let mut keys: Vec<&String> = object.keys().collect();
            // Sort them - Purpose: Fixed order
            keys.sort();
            // Rebuild the object - Purpose: In the sorted order
            Value::Object(keys.into_iter().map(|key| (key.clone(), report_writer_sorted(&object[key]))).collect::<Map<_, _>>())
        }
        // Arm for a simple value - Purpose: Nothing to change
        simple => simple.clone(),
    }
}

// Define a function called report_writer_json - Purpose: Readable JSON with a final line break
pub fn report_writer_json(value: &Value) -> String {
    // Write it with indentation - Purpose: People read it too
    format!("{:#}\n", report_writer_sorted(value))
}

// Define a function called report_writer_clean - Purpose: Input text must not add lines or control the terminal
pub fn report_writer_clean(text: &str) -> String {
    // Replace control characters - Purpose: One item stays on one line
    text.chars().map(|letter| if letter.is_control() { ' ' } else { letter }).collect()
}

// Define a function called report_writer_text - Purpose: A short report for people
pub fn report_writer_text(report: &ReadinessReport) -> String {
    // Write the heading lines - Purpose: The decision comes first
    let mut lines = vec![format!("decision: {}", report.decision), format!("previous release: {}", report_writer_clean(&report.previous_release_identifier)), format!("checked at: {}", report.checked_at), format!("listing captured at: {}", report.listing_captured_at)];
    // Loop over the items - Purpose: One line each
    for item in &report.items {
        // Choose what to show for the item - Purpose: The reference, or the stated reason
        let shown = item.reference.as_deref().or(item.reason.as_deref()).unwrap_or("");
        // Add the line - Purpose: Result, kind and place
        lines.push(format!("{}: {} {}", item.result, item.kind, report_writer_clean(shown)));
    }
    // Add the compatibility - Purpose: One line
    lines.push(format!("feature schema compatibility: {}", report.feature_schema_compatibility));
    // Loop over the plan findings - Purpose: One line each
    for finding in &report.rollout_findings {
        // Add the line - Purpose: Code and step
        lines.push(format!("rollout finding: {} {}", finding.code, report_writer_clean(finding.step.as_deref().unwrap_or(""))));
    }
    // Add the warnings - Purpose: One line each
    lines.extend(report.warnings.iter().map(|warning| format!("warning: {warning}")));
    // Add the limit sentence - Purpose: Always last
    lines.push(report.limit_statement.clone());
    // Join with a final line break - Purpose: Well formed text
    lines.join("\n") + "\n"
}
