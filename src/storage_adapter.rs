// Import the error makers - Purpose: Report input and output failures
use crate::error_model::{Outcome, error_model_input};
// Import the reading and writing traits - Purpose: Bounded reads and whole writes
use std::io::{Read, Write};
// Import the path type - Purpose: Local files
use std::path::{Path, PathBuf};

// Define the storage boundary - Purpose: Tests and clouds can replace local files
pub trait StorageAdapter {
    // Declare reading with a size limit - Purpose: Never load an oversized input
    fn storage_adapter_read(&self, location: &str, limit: usize) -> Outcome<Vec<u8>>;
    // Declare writing - Purpose: The record output
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()>;
    // Declare the comparison - Purpose: An output may not replace an input
    fn storage_adapter_same_location(&self, first: &str, second: &str) -> bool;
}

// Define local file storage - Purpose: The default with no cloud code
pub struct LocalStorage;

// Define a function called storage_adapter_resolved - Purpose: One spelling for one local file
fn storage_adapter_resolved(location: &str) -> PathBuf {
    // Look at it as a path - Purpose: Use path operations
    let path = Path::new(location);
    // Resolve the whole path, or the folder of a file that does not exist yet - Purpose: Dots and links vanish
    std::fs::canonicalize(path).unwrap_or_else(|_| {
        // Find the folder - Purpose: A bare name means the current folder
        let folder = path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(Path::new("."));
        // Join the resolved folder and the name - Purpose: Fall back to the text when nothing resolves
        match (std::fs::canonicalize(folder), path.file_name()) {
            // Arm for a resolved folder - Purpose: A stable full path
            (Ok(found), Some(name)) => found.join(name),
            // Arm for anything else - Purpose: Keep the given text
            _ => path.to_path_buf(),
        }
    })
}

// Implement the boundary for local files - Purpose: Read and write on this computer
impl StorageAdapter for LocalStorage {
    // Define the read - Purpose: At most the limit
    fn storage_adapter_read(&self, location: &str, limit: usize) -> Outcome<Vec<u8>> {
        // Conditional block: a cloud style address - Purpose: This build cannot reach it
        if location.contains("://") {
            // Refuse it - Purpose: Name the feature that is needed
            return Err(error_model_input(&format!("{location}: this build reads local files only; build with the cloud_storage feature for gs://, s3:// and abfss://")));
        }
        // Define the failure maker - Purpose: Name the file
        let fail = |problem: std::io::Error| error_model_input(&format!("cannot read {location}: {problem}"));
        // Look at the file - Purpose: Refuse folders, pipes and devices
        let about = std::fs::metadata(location).map_err(fail)?;
        // Conditional block: not an ordinary file - Purpose: Reading it could block forever
        if !about.is_file() {
            // Refuse it - Purpose: Say why
            return Err(error_model_input(&format!("cannot read {location}: not an ordinary file")));
        }
        // Start the buffer - Purpose: Filled by the bounded read
        let mut bytes = Vec::new();
        // Read one byte past the limit at most - Purpose: Detect an oversized file without loading it
        std::fs::File::open(location).map_err(fail)?.take(limit as u64 + 1).read_to_end(&mut bytes).map_err(fail)?;
        // Conditional block: over the limit - Purpose: Bound the memory used
        if bytes.len() > limit {
            // Refuse it - Purpose: Give the number
            return Err(error_model_input(&format!("cannot read {location}: larger than the limit of {limit} bytes")));
        }
        // Hand back the bytes - Purpose: Complete content
        Ok(bytes)
    }

    // Define the write - Purpose: The whole file appears or nothing changes
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Conditional block: a cloud style address - Purpose: This build cannot reach it
        if location.contains("://") {
            // Refuse it - Purpose: Name the feature that is needed
            return Err(error_model_input(&format!("{location}: this build writes local files only; build with the cloud_storage feature")));
        }
        // Conditional block: something that is not an ordinary file is there - Purpose: Never replace a link, device or folder
        if std::fs::symlink_metadata(location).is_ok_and(|about| !about.file_type().is_file()) {
            // Refuse it - Purpose: Say why
            return Err(error_model_input(&format!("cannot write {location}: it exists and is not an ordinary file")));
        }
        // Name a temporary file beside the target - Purpose: Renaming inside one folder is atomic
        let temporary = format!("{location}.{}.partial", std::process::id());
        // Create and fill it, then rename it - Purpose: Never overwrite an existing temporary file
        let written = std::fs::OpenOptions::new().write(true).create_new(true).open(&temporary).and_then(|mut file| file.write_all(bytes).and_then(|()| file.sync_all()).and_then(|()| std::fs::rename(&temporary, location)).inspect_err(|_| {
            // Remove the partial file - Purpose: Leave nothing behind
            let _ = std::fs::remove_file(&temporary);
        }));
        // Turn a failure into an input error - Purpose: Exit code three
        written.map_err(|problem| error_model_input(&format!("cannot write {location}: {problem}")))
    }

    // Define the comparison - Purpose: Catch other spellings, links and hard links
    fn storage_adapter_same_location(&self, first: &str, second: &str) -> bool {
        // Conditional block: the resolved paths agree - Purpose: Dots and symbolic links
        if storage_adapter_resolved(first) == storage_adapter_resolved(second) {
            // Report the match - Purpose: Same file
            return true;
        }
        // Apply the attribute below to the next item - Purpose: File numbers exist on Unix systems
        #[cfg(unix)]
        // Conditional block: both exist - Purpose: Hard links share a device and file number
        if let (Ok(one), Ok(two)) = (std::fs::metadata(first), std::fs::metadata(second)) {
            // Import the Unix details - Purpose: Read the numbers
            use std::os::unix::fs::MetadataExt;
            // Compare them - Purpose: Same file under two names
            return one.dev() == two.dev() && one.ino() == two.ino();
        }
        // Report no match - Purpose: Different files
        false
    }
}
