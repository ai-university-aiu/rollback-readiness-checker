// Apply the attribute below to the next item - Purpose: Allow printing, copying and comparing
#[derive(Debug, Clone, Copy, PartialEq)]
// Define the kinds of failure - Purpose: Each kind has its own exit code
pub enum ErrorKind {
    // A usage, configuration or schema problem - Purpose: Exit code two
    Schema,
    // An input that cannot be read or an output that cannot be written - Purpose: Exit code three
    Input,
    // A fault inside the tool - Purpose: Exit code four
    Internal,
}

// Apply the attribute below to the next item - Purpose: Allow printing in test failures
#[derive(Debug)]
// Define one failure - Purpose: Carry the kind and a plain message
pub struct ToolError {
    // Hold the kind - Purpose: Choose the exit code
    pub kind: ErrorKind,
    // Hold the message - Purpose: Tell the reader what to fix
    pub message: String,
}

// Name the result type - Purpose: Shorter function headers
pub type Outcome<T> = Result<T, ToolError>;

// Define a function called error_model_exit_code with a kind - Purpose: Keep the documented numbers in one place
pub fn error_model_exit_code(kind: ErrorKind) -> i32 {
    // Choose by kind - Purpose: Two, three or four
    match kind {
        // Arm for a schema problem - Purpose: The documented number
        ErrorKind::Schema => 2,
        // Arm for an input problem - Purpose: The documented number
        ErrorKind::Input => 3,
        // Arm for an internal fault - Purpose: The documented number
        ErrorKind::Internal => 4,
    }
}

// Define a function called error_model_schema with a message - Purpose: Make a schema error
pub fn error_model_schema(message: &str) -> ToolError {
    // Build the error - Purpose: Kind and message together
    ToolError { kind: ErrorKind::Schema, message: message.to_string() }
}

// Define a function called error_model_input with a message - Purpose: Make an input error
pub fn error_model_input(message: &str) -> ToolError {
    // Build the error - Purpose: Kind and message together
    ToolError { kind: ErrorKind::Input, message: message.to_string() }
}
