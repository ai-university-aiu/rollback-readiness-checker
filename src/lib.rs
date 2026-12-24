// Declare the listing module - Purpose: Read what is stored now
pub mod artifact_listing;
// Apply the attribute below to the next item - Purpose: Build cloud access only when asked for
#[cfg(feature = "cloud_storage")]
// Declare the cloud module - Purpose: Reach gs, s3 and abfss locations
pub mod cloud_storage;
// Declare the command line module - Purpose: Arguments, exit codes and wiring
pub mod command_line;
// Declare the error module - Purpose: One error type for the whole tool
pub mod error_model;
// Declare the decision module - Purpose: Decide whether the rollback is provable
pub mod readiness_check;
// Declare the record module - Purpose: Write the evidence and its hash chain
pub mod readiness_record;
// Declare the manifest module - Purpose: Read release manifests
pub mod release_manifest;
// Declare the report module - Purpose: Write JSON and text
pub mod report_writer;
// Declare the rollout module - Purpose: Check the meaning of a rollout plan
pub mod rollout_lint;
// Declare the storage module - Purpose: The reading and writing boundary
pub mod storage_adapter;
// Declare the strict parser module - Purpose: Refuse repeated keys
pub mod strict_json;
// Declare the time module - Purpose: Read and write times without a time library
pub mod time_stamp;
