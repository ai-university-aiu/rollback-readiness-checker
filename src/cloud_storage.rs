// Import the error makers - Purpose: Report input failures
use crate::error_model::{Outcome, error_model_input};
// Import the storage boundary and local storage - Purpose: Local paths behave as before
use crate::storage_adapter::{LocalStorage, StorageAdapter};
// Import the Amazon store builder - Purpose: s3 addresses
use object_store::aws::AmazonS3Builder;
// Import the Azure store builder - Purpose: abfss addresses
use object_store::azure::MicrosoftAzureBuilder;
// Import the Google store builder - Purpose: gs addresses
use object_store::gcp::{GcpCredential, GoogleCloudStorageBuilder};
// Import the object path - Purpose: Name an object inside a bucket
use object_store::path::Path as ObjectPath;
// Import the store traits - Purpose: Get and put objects
use object_store::{ObjectStore, ObjectStoreExt, StaticCredentialProvider};
// Import the shared pointer - Purpose: Stores are shared
use std::sync::Arc;

// Apply the attribute below to the next item - Purpose: Allow printing, copying and comparing
#[derive(Debug, Clone, PartialEq)]
// Define one cloud address - Purpose: The parsed parts
pub struct CloudLocation {
    // Hold the scheme - Purpose: Which cloud
    pub scheme: String,
    // Hold the bucket or container - Purpose: Where to look
    pub container: String,
    // Hold the Azure account - Purpose: Only the long form names it
    pub account: Option<String>,
    // Hold the object name - Purpose: What to read or write
    pub key: String,
}

// Define the store opener - Purpose: Tests can supply a stand-in store
pub type StoreOpener = Box<dyn Fn(&CloudLocation) -> Outcome<Arc<dyn ObjectStore>>>;

// Define a function called cloud_storage_parse_location - Purpose: Read a cloud address or say it is a local path
pub fn cloud_storage_parse_location(location: &str) -> Outcome<Option<CloudLocation>> {
    // Conditional block: no scheme - Purpose: A local path
    let Some((scheme, rest)) = location.split_once("://") else {
        // Return nothing - Purpose: Local storage handles it
        return Ok(None);
    };
    // Define the failure maker - Purpose: Name the address
    let refuse = || error_model_input(&format!("{location}: not a usable address; write gs://bucket/path, s3://bucket/path or abfss://container@account.dfs.core.windows.net/path"));
    // Split the bucket part from the object name - Purpose: Both are needed
    let (authority, key) = rest.split_once('/').ok_or_else(refuse)?;
    // Read the container and the account - Purpose: Azure writes both before the slash
    let (container, account) = match (scheme, authority.split_once('@')) {
        // Arm for the long Azure form - Purpose: Only Microsoft hosts, so credentials never go elsewhere
        ("abfss", Some((container, host))) => {
            // Read the account name from the host - Purpose: Refuse other hosts
            let account = [".dfs.core.windows.net", ".blob.core.windows.net"].iter().find_map(|end| host.strip_suffix(end)).filter(|name| !name.is_empty() && !name.contains('.')).ok_or_else(refuse)?;
            // Return both - Purpose: Container and account
            (container, Some(account.to_string()))
        }
        // Arm for the other supported forms - Purpose: A plain bucket or container
        ("gs" | "s3" | "abfss", None) => (authority, None),
        // Arm for anything else - Purpose: Unknown scheme or stray user name
        _ => return Err(refuse()),
    };
    // Conditional block: empty or dotted parts - Purpose: One address must mean one object
    if container.is_empty() || key.split('/').any(|part| part.is_empty() || part == "." || part == "..") {
        // Refuse it - Purpose: Say what is accepted
        return Err(refuse());
    }
    // Conditional block: the store library would refuse the name - Purpose: Never read or write another name instead
    if ObjectPath::parse(key).is_err() {
        // Refuse it - Purpose: Say what is accepted
        return Err(refuse());
    }
    // Return the parts - Purpose: Ready to open
    Ok(Some(CloudLocation { scheme: scheme.to_string(), container: container.to_string(), account, key: key.to_string() }))
}

// Define a function called cloud_storage_open_store - Purpose: Open the real store with the standard credential search
fn cloud_storage_open_store(place: &CloudLocation) -> Outcome<Arc<dyn ObjectStore>> {
    // Define the failure maker - Purpose: A short message without any secret
    let fail = |_| error_model_input(&format!("the store for {}://{} could not be set up; check the standard credential settings", place.scheme, place.container));
    // Choose by the scheme - Purpose: One builder for each cloud
    let store: Arc<dyn ObjectStore> = match place.scheme.as_str() {
        // Arm for Amazon - Purpose: Settings come from the environment
        "s3" => Arc::new(AmazonS3Builder::from_env().with_bucket_name(&place.container).build().map_err(fail)?),
        // Arm for Azure - Purpose: Settings come from the environment
        "abfss" => {
            // Start from the environment - Purpose: Standard settings
            let mut builder = MicrosoftAzureBuilder::from_env().with_container_name(&place.container);
            // Conditional block: the address names an account - Purpose: It wins
            if let Some(account) = &place.account {
                // Set it - Purpose: From the address
                builder = builder.with_account(account);
            }
            // Build the store - Purpose: Ready to use
            Arc::new(builder.build().map_err(fail)?)
        }
        // Arm for Google - Purpose: The only scheme left
        _ => {
            // Start from the environment - Purpose: Standard settings
            let mut builder = GoogleCloudStorageBuilder::from_env().with_bucket_name(&place.container);
            // Read the emulator setting - Purpose: Local test emulators only
            let emulator = std::env::var("STORAGE_EMULATOR_HOST").unwrap_or_default();
            // Conditional block: an emulator is named - Purpose: No real credential is sent
            if !emulator.trim().is_empty() {
                // Add a scheme when none is written - Purpose: Emulators speak plain http
                let base = if emulator.contains("://") { emulator.trim().to_string() } else { format!("http://{}", emulator.trim()) };
                // Point at the emulator with a placeholder credential - Purpose: Nothing secret leaves
                builder = builder.with_base_url(&base).with_skip_signature(true).with_credentials(Arc::new(StaticCredentialProvider::new(GcpCredential { bearer: "local-emulator-placeholder".to_string() })));
                // Allow plain http - Purpose: The emulator has no certificate
                builder = builder.with_client_options(object_store::ClientOptions::new().with_allow_http(true));
            }
            // Build the store - Purpose: Ready to use
            Arc::new(builder.build().map_err(fail)?)
        }
    };
    // Return the store - Purpose: The caller uses it
    Ok(store)
}

// Define the cloud capable storage - Purpose: Local paths and three clouds
pub struct CloudStorage {
    // Hold the opener - Purpose: Real stores or a stand-in
    pub opener: StoreOpener,
}

// Implement the default - Purpose: Real stores
impl Default for CloudStorage {
    // Define the default - Purpose: Use the standard credential search
    fn default() -> Self {
        // Build it - Purpose: With the real opener
        CloudStorage { opener: Box::new(cloud_storage_open_store) }
    }
}

// Define a function called cloud_storage_wait - Purpose: Run one asynchronous operation to its end
fn cloud_storage_wait<T>(work: impl Future<Output = Outcome<T>>) -> Outcome<T> {
    // Build a small runtime - Purpose: One operation at a time
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|problem| error_model_input(&problem.to_string()))?;
    // Run the operation - Purpose: Wait for the answer
    runtime.block_on(work)
}

// Implement the boundary - Purpose: Send each address to the right place
impl StorageAdapter for CloudStorage {
    // Define the read - Purpose: At most the limit
    fn storage_adapter_read(&self, location: &str, limit: usize) -> Outcome<Vec<u8>> {
        // Conditional block: a local path - Purpose: Unchanged behavior
        let Some(place) = cloud_storage_parse_location(location)? else {
            // Read the file - Purpose: Local storage
            return LocalStorage.storage_adapter_read(location, limit);
        };
        // Open the store - Purpose: For this bucket
        let store = (self.opener)(&place)?;
        // Name the object exactly as written - Purpose: No re-encoding
        let object = ObjectPath::parse(&place.key).map_err(|_| error_model_input(&format!("{location}: not a usable object name")))?;
        // Define the failure maker - Purpose: Name the address and never show a secret
        let fail = |problem: object_store::Error| error_model_input(&format!("cannot read {location}: {}", if matches!(problem, object_store::Error::NotFound { .. }) { "not found" } else { "the store refused or could not be reached" }));
        // Run the download - Purpose: Check the size before taking the content
        cloud_storage_wait(async {
            // Ask for the object - Purpose: The answer carries the size first
            let answer = store.get(&object).await.map_err(fail)?;
            // Conditional block: over the limit - Purpose: Bound the memory used
            if answer.meta.size > limit as u64 {
                // Refuse it - Purpose: Give the number
                return Err(error_model_input(&format!("cannot read {location}: larger than the limit of {limit} bytes")));
            }
            // Take the content - Purpose: The whole object
            Ok(answer.bytes().await.map_err(fail)?.to_vec())
        })
    }

    // Define the write - Purpose: One whole object
    fn storage_adapter_write(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Conditional block: a local path - Purpose: Unchanged behavior
        let Some(place) = cloud_storage_parse_location(location)? else {
            // Write the file - Purpose: Local storage
            return LocalStorage.storage_adapter_write(location, bytes);
        };
        // Open the store - Purpose: For this bucket
        let store = (self.opener)(&place)?;
        // Name the object exactly as written - Purpose: No re-encoding
        let object = ObjectPath::parse(&place.key).map_err(|_| error_model_input(&format!("{location}: not a usable object name")))?;
        // Run the upload - Purpose: Report a refusal as an output failure
        cloud_storage_wait(async {
            // Put the object - Purpose: Replace or create
            store.put(&object, bytes.to_vec().into()).await.map(|_| ()).map_err(|_| error_model_input(&format!("cannot write {location}: the store refused or could not be reached")))
        })
    }

    // Define the comparison - Purpose: An output may not replace an input
    fn storage_adapter_same_location(&self, first: &str, second: &str) -> bool {
        // Choose by what the two addresses are - Purpose: Cloud parts or local files
        match (cloud_storage_parse_location(first), cloud_storage_parse_location(second)) {
            // Arm for two cloud addresses - Purpose: The short and long Azure forms name one object
            (Ok(Some(one)), Ok(Some(two))) => one.scheme == two.scheme && one.container == two.container && one.key == two.key && (one.account.is_none() || two.account.is_none() || one.account == two.account),
            // Arm for two local paths - Purpose: Resolve links and dots
            (Ok(None), Ok(None)) => LocalStorage.storage_adapter_same_location(first, second),
            // Arm for a mix or a bad address - Purpose: Equal text only
            _ => first == second,
        }
    }
}
