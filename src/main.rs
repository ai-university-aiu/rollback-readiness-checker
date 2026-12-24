// Import the library entry point - Purpose: The program only wires the library to the process
use rollback_readiness_checker::command_line::command_line_execute;
// Import the real clock - Purpose: The time of this computer
use rollback_readiness_checker::time_stamp::SystemClock;

// Define a function called main_run - Purpose: Choose the storage that was built in
fn main_run(arguments: &[String]) -> i32 {
    // Apply the attribute below to the next item - Purpose: Cloud build only
    #[cfg(feature = "cloud_storage")]
    // Make the cloud capable storage - Purpose: Local paths behave as before
    let storage = rollback_readiness_checker::cloud_storage::CloudStorage::default();
    // Apply the attribute below to the next item - Purpose: Default build only
    #[cfg(not(feature = "cloud_storage"))]
    // Make the local storage - Purpose: No cloud code at all
    let storage = rollback_readiness_checker::storage_adapter::LocalStorage;
    // Run the command - Purpose: Real streams and real clock
    command_line_execute(arguments, &storage, &SystemClock, &mut std::io::stdout(), &mut std::io::stderr())
}

// Define the main function - Purpose: Exit with the code and never show a stack trace
fn main() {
    // Silence the default panic message - Purpose: A short message is printed instead
    std::panic::set_hook(Box::new(|_| {}));
    // Collect the arguments - Purpose: Text that is not valid Unicode is replaced, not fatal
    let arguments: Vec<String> = std::env::args_os().map(|word| word.to_string_lossy().into_owned()).collect();
    // Run and catch a crash - Purpose: A crash becomes exit code four
    let code = std::panic::catch_unwind(|| main_run(&arguments)).unwrap_or_else(|_| {
        // Say what happened - Purpose: Point at the detail setting
        eprintln!("rollback_readiness_checker: internal error: the program stopped unexpectedly");
        // Return the code - Purpose: Internal error
        4
    });
    // Exit - Purpose: Report the result to the shell
    std::process::exit(code);
}
