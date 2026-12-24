// Import the plan type - Purpose: The thing being checked
use crate::release_manifest::RolloutPlan;

// Apply the attribute below to the next item - Purpose: Allow printing, comparing and writing
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
// Define one rollout finding - Purpose: A code and the step it is about
pub struct RolloutFinding {
    // Hold the code - Purpose: Stable name of the defect
    pub code: String,
    // Hold the step name - Purpose: Absent when the whole plan is at fault
    pub step: Option<String>,
}

// Define a function called rollout_lint_findings - Purpose: Check the meaning of a rollout plan
pub fn rollout_lint_findings(plan: Option<&RolloutPlan>, previous_identifier: &str) -> Vec<RolloutFinding> {
    // Conditional block: no plan - Purpose: The plan is optional
    let Some(plan) = plan else {
        // Return nothing - Purpose: Nothing to check
        return Vec::new();
    };
    // Conditional block: a plan without steps - Purpose: It says nothing about going back
    if plan.steps.is_empty() {
        // Return the one finding - Purpose: The whole plan is at fault
        return vec![RolloutFinding { code: "rollout_plan_empty".to_string(), step: None }];
    }
    // Start the list - Purpose: Findings in plan order
    let mut findings = Vec::new();
    // Remember the traffic of the step before - Purpose: Traffic should not fall
    let mut before = 0.0;
    // Loop over the steps - Purpose: Check each one
    for step in &plan.steps {
        // Define the recorder - Purpose: Name this step in a finding
        let mut record = |code: &str| findings.push(RolloutFinding { code: code.to_string(), step: Some(step.name.clone()) });
        // Choose by the named target - Purpose: A canary needs one and it must be right
        match step.rollback_target.as_deref() {
            // Arm for a canary without a target - Purpose: Nowhere to go back to
            None if step.traffic_percent < 100.0 => record("canary_step_without_rollback_target"),
            // Arm for a wrong target - Purpose: Only the checked release is known to be ready
            Some(target) if target != previous_identifier => record("rollback_target_not_previous_release"),
            // Arm for a correct step - Purpose: Nothing to report
            _ => {}
        }
        // Conditional block: less traffic than before - Purpose: The order looks wrong
        if step.traffic_percent < before {
            // Record it - Purpose: Name the step
            record("rollout_traffic_decreases");
        }
        // Keep the share - Purpose: Compare with the next step
        before = step.traffic_percent;
    }
    // Return the findings - Purpose: Possibly none
    findings
}
