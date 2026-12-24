// Import the listing reader - Purpose: One of the inputs
use crate::artifact_listing::artifact_listing_from_bytes;
// Import the error types - Purpose: Turn failures into exit codes
use crate::error_model::{ErrorKind, Outcome, error_model_exit_code, error_model_schema};
// Import the decision - Purpose: The core of both commands
use crate::readiness_check::{ReadinessReport, readiness_check_evaluate};
// Import the record functions - Purpose: The record command
use crate::readiness_record::{RecordInputs, readiness_record_build, readiness_record_sha256};
// Import the manifest reader - Purpose: One of the inputs
use crate::release_manifest::release_manifest_from_bytes;
// Import the writers - Purpose: JSON and text output
use crate::report_writer::{report_writer_clean, report_writer_json, report_writer_text};
// Import the storage boundary - Purpose: All file access goes through it
use crate::storage_adapter::StorageAdapter;
// Import the time tools - Purpose: The stated time and the clock
use crate::time_stamp::{Clock, time_stamp_parse};
// Import the argument parser - Purpose: Usage and help text
use clap::{Args, Parser, Subcommand, ValueEnum};
// Import the value builder - Purpose: The schema answer
use serde_json::json;

// Define the manifest size limit - Purpose: Five mebibytes
pub const COMMAND_LINE_MANIFEST_LIMIT: usize = 5 * 1024 * 1024;
// Define the listing and record size limit - Purpose: Thirty two mebibytes
pub const COMMAND_LINE_LARGE_LIMIT: usize = 32 * 1024 * 1024;

// Apply the attribute below to the next item - Purpose: Generate the parser
#[derive(Parser)]
// Apply the attribute below to the next item - Purpose: Name, version and description for help
#[command(name = "rollback_readiness_checker", version, about = "Checks that everything the previous release needs still exists and still has the recorded hash.")]
// Define the whole command line - Purpose: One subcommand
struct Request {
    // Apply the attribute below to the next item - Purpose: The first word chooses the command
    #[command(subcommand)]
    // Hold the command - Purpose: Dispatch on it
    command: Command,
}

// Apply the attribute below to the next item - Purpose: Generate the parser
#[derive(Subcommand)]
// Define the three commands - Purpose: The contract
enum Command {
    /// Say whether a rollback to the previous release is provable
    // Apply the attribute below to the next item - Purpose: The documented name
    #[command(name = "check")]
    // Define the check command - Purpose: Report to standard output
    Check(CheckArguments),
    /// Write a readiness record
    // Apply the attribute below to the next item - Purpose: The documented name
    #[command(name = "record")]
    // Define the record command - Purpose: Report to a file
    Record(RecordArguments),
    /// Check that a release manifest is well formed
    // Apply the attribute below to the next item - Purpose: The documented name
    #[command(name = "check_schema")]
    // Define the schema command - Purpose: Validate only
    CheckSchema {
        /// The manifest to validate
        // Apply the attribute below to the next item - Purpose: A named option
        #[arg(long = "previous")]
        // Hold the manifest location - Purpose: The only input
        previous: String,
    },
}

// Apply the attribute below to the next item - Purpose: Generate the parser
#[derive(Args)]
// Define the time options - Purpose: Shared by check and record
struct TimeArguments {
    /// The time the check is as of, as YYYY-MM-DDTHH:MM:SSZ (default: now)
    // Apply the attribute below to the next item - Purpose: The documented spelling
    #[arg(long = "as_of")]
    // Hold the stated time - Purpose: Repeatable output
    as_of: Option<String>,
    /// Warn when the listing is older than this many days
    // Apply the attribute below to the next item - Purpose: The documented spelling and default
    #[arg(long = "maximum_listing_age_days", default_value_t = 7)]
    // Hold the age limit - Purpose: For the stale warning
    maximum_listing_age_days: u32,
}

// Apply the attribute below to the next item - Purpose: Choose from fixed words
#[derive(Clone, Copy, ValueEnum)]
// Define the output forms - Purpose: For programs or for people
enum OutputFormat {
    // The JSON form - Purpose: The default
    Json,
    // The text form - Purpose: For people
    Text,
}

// Apply the attribute below to the next item - Purpose: Generate the parser
#[derive(Args)]
// Define the options of check - Purpose: Three inputs and the form
struct CheckArguments {
    /// The manifest of the previous release
    // Apply the attribute below to the next item - Purpose: A named option
    #[arg(long = "previous")]
    // Hold the previous manifest location - Purpose: The rollback target
    previous: String,
    /// The manifest of the release that is serving now
    // Apply the attribute below to the next item - Purpose: A named option
    #[arg(long = "current")]
    // Hold the current manifest location - Purpose: Compatibility and rollout plan
    current: String,
    /// The offline listing of what is stored
    // Apply the attribute below to the next item - Purpose: A named option
    #[arg(long = "listing")]
    // Hold the listing location - Purpose: What exists
    listing: String,
    /// The form of the report
    // Apply the attribute below to the next item - Purpose: The documented spelling and default
    #[arg(long = "output_format", value_enum, default_value_t = OutputFormat::Json)]
    // Hold the form - Purpose: JSON or text
    output_format: OutputFormat,
    // Apply the attribute below to the next item - Purpose: Add the shared options
    #[command(flatten)]
    // Hold the time options - Purpose: Stated time and age limit
    time: TimeArguments,
}

// Apply the attribute below to the next item - Purpose: Generate the parser
#[derive(Args)]
// Define the options of record - Purpose: Inputs and the output
struct RecordArguments {
    /// The manifest of the previous release
    // Apply the attribute below to the next item - Purpose: A named option
    #[arg(long = "previous")]
    // Hold the previous manifest location - Purpose: The rollback target
    previous: String,
    /// The offline listing of what is stored
    // Apply the attribute below to the next item - Purpose: A named option
    #[arg(long = "listing")]
    // Hold the listing location - Purpose: What exists
    listing: String,
    /// Where to write the readiness record
    // Apply the attribute below to the next item - Purpose: A named option
    #[arg(long = "output")]
    // Hold the output location - Purpose: The record
    output: String,
    /// The manifest of the release that is serving now (optional)
    // Apply the attribute below to the next item - Purpose: A named option
    #[arg(long = "current")]
    // Hold the current manifest location - Purpose: Without it compatibility is not checked
    current: Option<String>,
    /// An earlier readiness record to chain to (optional)
    // Apply the attribute below to the next item - Purpose: The documented spelling
    #[arg(long = "previous_record")]
    // Hold the earlier record location - Purpose: The hash chain
    previous_record: Option<String>,
    // Apply the attribute below to the next item - Purpose: Add the shared options
    #[command(flatten)]
    // Hold the time options - Purpose: Stated time and age limit
    time: TimeArguments,
}

// Define the evaluation of the inputs - Purpose: The report and the hashes of what was read
type Evaluation = (ReadinessReport, RecordInputs);

// Define a function called command_line_evaluate - Purpose: Read the inputs and decide
fn command_line_evaluate(storage: &dyn StorageAdapter, clock: &dyn Clock, previous: &str, current: Option<&str>, listing: &str, time: &TimeArguments) -> Outcome<Evaluation> {
    // Choose the stated time - Purpose: The option wins over the clock
    let as_of = match &time.as_of {
        // Arm for a given time - Purpose: It must be well formed
        Some(text) => time_stamp_parse(text).ok_or_else(|| error_model_schema("--as_of must be written as YYYY-MM-DDTHH:MM:SSZ"))?,
        // Arm for none - Purpose: Ask the clock
        None => clock.clock_now_seconds(),
    };
    // Read the previous manifest - Purpose: The rollback target
    let previous_bytes = storage.storage_adapter_read(previous, COMMAND_LINE_MANIFEST_LIMIT)?;
    // Read the current manifest when given - Purpose: It is optional for record
    let current_bytes = current.map(|location| storage.storage_adapter_read(location, COMMAND_LINE_MANIFEST_LIMIT)).transpose()?;
    // Read the listing - Purpose: What exists
    let listing_bytes = storage.storage_adapter_read(listing, COMMAND_LINE_LARGE_LIMIT)?;
    // Parse the previous manifest - Purpose: Stop on the first broken input
    let old = release_manifest_from_bytes(&previous_bytes)?;
    // Parse the current manifest - Purpose: When given
    let new = current_bytes.as_deref().map(release_manifest_from_bytes).transpose()?;
    // Parse the listing - Purpose: What exists
    let found = artifact_listing_from_bytes(&listing_bytes)?;
    // Decide - Purpose: The pure core
    let report = readiness_check_evaluate(&old, new.as_ref(), &found, as_of, time.maximum_listing_age_days);
    // Hash what was read - Purpose: The record names its inputs
    let inputs = RecordInputs { previous_manifest_sha256: readiness_record_sha256(&previous_bytes), current_manifest_sha256: current_bytes.as_deref().map(readiness_record_sha256), listing_sha256: readiness_record_sha256(&listing_bytes) };
    // Hand back both - Purpose: Check uses one and record uses both
    Ok((report, inputs))
}

// Define a function called command_line_verdict - Purpose: Zero for provable and one otherwise
fn command_line_verdict(report: &ReadinessReport) -> i32 {
    // Compare the decision - Purpose: Only one word is a pass
    if report.decision == "rollback_provable" { 0 } else { 1 }
}

// Define a function called command_line_run - Purpose: Carry out one command and return the exit code and the output
fn command_line_run(command: Command, storage: &dyn StorageAdapter, clock: &dyn Clock) -> Outcome<(i32, String)> {
    // Choose by the command - Purpose: Three commands
    match command {
        // Arm for check_schema - Purpose: Validate one manifest
        Command::CheckSchema { previous } => {
            // Read and parse it - Purpose: Failures carry their own code
            let manifest = release_manifest_from_bytes(&storage.storage_adapter_read(&previous, COMMAND_LINE_MANIFEST_LIMIT)?)?;
            // Answer - Purpose: Name what was validated
            Ok((0, report_writer_json(&json!({"valid": true, "release_identifier": manifest.release_identifier}))))
        }
        // Arm for check - Purpose: Report to standard output
        Command::Check(arguments) => {
            // Evaluate - Purpose: Read and decide
            let (report, _) = command_line_evaluate(storage, clock, &arguments.previous, Some(&arguments.current), &arguments.listing, &arguments.time)?;
            // Write the chosen form - Purpose: JSON or text
            let text = match arguments.output_format {
                // Arm for JSON - Purpose: For programs
                OutputFormat::Json => report_writer_json(&json!(report)),
                // Arm for text - Purpose: For people
                OutputFormat::Text => report_writer_text(&report),
            };
            // Answer - Purpose: Code and report
            Ok((command_line_verdict(&report), text))
        }
        // Arm for record - Purpose: Report to a file
        Command::Record(arguments) => {
            // List the inputs - Purpose: None may be replaced
            let inputs = [Some(&arguments.previous), Some(&arguments.listing), arguments.current.as_ref(), arguments.previous_record.as_ref()];
            // Conditional block: the output is an input - Purpose: Refuse before reading anything
            if inputs.into_iter().flatten().any(|input| storage.storage_adapter_same_location(input, &arguments.output)) {
                // Refuse it - Purpose: Say why
                return Err(error_model_schema("--output names the same place as an input"));
            }
            // Evaluate - Purpose: Read and decide
            let (report, hashes) = command_line_evaluate(storage, clock, &arguments.previous, arguments.current.as_deref(), &arguments.listing, &arguments.time)?;
            // Read the earlier record when given - Purpose: The optional chain
            let earlier = arguments.previous_record.as_deref().map(|location| storage.storage_adapter_read(location, COMMAND_LINE_LARGE_LIMIT)).transpose()?;
            // Build the record - Purpose: Evidence with its own hash
            let record = readiness_record_build(&report, &hashes, earlier.as_deref())?;
            // Write it - Purpose: A finding is recorded too
            storage.storage_adapter_write(&arguments.output, report_writer_json(&record).as_bytes())?;
            // Answer - Purpose: A short line naming the decision
            Ok((command_line_verdict(&report), format!("{}: record written to {}\n", report.decision, arguments.output)))
        }
    }
}

// Define a function called command_line_execute - Purpose: Parse the words, run and report
pub fn command_line_execute(arguments: &[String], storage: &dyn StorageAdapter, clock: &dyn Clock, out: &mut dyn std::io::Write, err: &mut dyn std::io::Write) -> i32 {
    // Parse the words - Purpose: Help and usage errors come back as errors
    let request = match Request::try_parse_from(arguments) {
        // Arm for a good command line - Purpose: Continue
        Ok(found) => found,
        // Arm for help or version - Purpose: Not an error
        Err(problem) if problem.exit_code() == 0 => {
            // Print the text - Purpose: Standard output
            return if write!(out, "{problem}").is_ok() { 0 } else { 3 };
        }
        // Arm for a usage error - Purpose: Exit code two
        Err(problem) => {
            // Print the explanation - Purpose: Standard error
            let _ = write!(err, "{problem}");
            // Return the code - Purpose: Usage error
            return 2;
        }
    };
    // Run the command - Purpose: Either an answer or a failure
    match command_line_run(request.command, storage, clock) {
        // Arm for an answer - Purpose: A failed write of the report is an output failure
        Ok((code, text)) => if out.write_all(text.as_bytes()).and_then(|()| out.flush()).is_ok() { code } else { 3 },
        // Arm for a failure - Purpose: Short message and the matching code
        Err(problem) => {
            // Choose the label - Purpose: An internal fault is named as such
            let label = if problem.kind == ErrorKind::Internal { "internal error: " } else { "" };
            // Print the message - Purpose: Standard error
            let _ = writeln!(err, "rollback_readiness_checker: {label}{}", report_writer_clean(&problem.message));
            // Return the code - Purpose: From the kind
            error_model_exit_code(problem.kind)
        }
    }
}
