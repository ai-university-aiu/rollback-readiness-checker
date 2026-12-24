// Import the error makers - Purpose: Report schema and input failures
use crate::error_model::{Outcome, error_model_input, error_model_schema};
// Import the visitor traits - Purpose: Walk the document while it is parsed
use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
// Import the value types - Purpose: The parsed result
use serde_json::{Map, Number, Value};
// Import the shared cell - Purpose: Remember a repeated key across the walk
use std::cell::RefCell;

// Apply the attribute below to the next item - Purpose: Copy the walker into nested values
#[derive(Clone, Copy)]
// Define the walker - Purpose: Carry the note of a repeated key
struct StrictSeed<'a> {
    // Hold the note - Purpose: Tell a repeat apart from bad text
    repeated: &'a RefCell<Option<String>>,
}

// Implement the seed trait - Purpose: Start a visit of one value
impl<'de> DeserializeSeed<'de> for StrictSeed<'_> {
    // Name the produced type - Purpose: A JSON value
    type Value = Value;

    // Define the start of a visit - Purpose: Accept any kind of value
    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        // Visit the value - Purpose: The parser calls back by kind
        deserializer.deserialize_any(self)
    }
}

// Implement the visitor trait - Purpose: Build values and watch object keys
impl<'de> Visitor<'de> for StrictSeed<'_> {
    // Name the produced type - Purpose: A JSON value
    type Value = Value;

    // Define the description - Purpose: The parser uses it in messages
    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        // Describe what is accepted - Purpose: Any JSON value
        formatter.write_str("a JSON value")
    }

    // Define the null visit - Purpose: Keep null
    fn visit_unit<E: Error>(self) -> Result<Value, E> {
        // Return null - Purpose: Same meaning
        Ok(Value::Null)
    }

    // Define the true or false visit - Purpose: Keep the value
    fn visit_bool<E: Error>(self, value: bool) -> Result<Value, E> {
        // Return it - Purpose: Same meaning
        Ok(Value::Bool(value))
    }

    // Define the signed number visit - Purpose: Keep the value
    fn visit_i64<E: Error>(self, value: i64) -> Result<Value, E> {
        // Return it - Purpose: Same meaning
        Ok(Value::Number(value.into()))
    }

    // Define the unsigned number visit - Purpose: Keep the value
    fn visit_u64<E: Error>(self, value: u64) -> Result<Value, E> {
        // Return it - Purpose: Same meaning
        Ok(Value::Number(value.into()))
    }

    // Define the fraction visit - Purpose: Keep the value
    fn visit_f64<E: Error>(self, value: f64) -> Result<Value, E> {
        // Return it, or null if it is not finite - Purpose: JSON text cannot write such numbers
        Ok(Number::from_f64(value).map_or(Value::Null, Value::Number))
    }

    // Define the text visit - Purpose: Keep the value
    fn visit_str<E: Error>(self, value: &str) -> Result<Value, E> {
        // Return it - Purpose: Same meaning
        Ok(Value::String(value.to_string()))
    }

    // Define the list visit - Purpose: Check every member
    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Value, A::Error> {
        // Start the list - Purpose: Gather members
        let mut members = Vec::new();
        // Loop over the members - Purpose: Each is walked strictly
        while let Some(member) = sequence.next_element_seed(self)? {
            // Keep the member - Purpose: Order is preserved
            members.push(member);
        }
        // Return the list - Purpose: Finished value
        Ok(Value::Array(members))
    }

    // Define the object visit - Purpose: Refuse a key that appears twice
    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Value, A::Error> {
        // Start the object - Purpose: Gather keys and values
        let mut object = Map::new();
        // Loop over the keys - Purpose: Check each one
        while let Some(key) = access.next_key::<String>()? {
            // Conditional block: the key was seen - Purpose: A repeat hides one of the two values
            if object.contains_key(&key) {
                // Note the repeat - Purpose: Report it as a schema error
                *self.repeated.borrow_mut() = Some(key.clone());
                // Stop the parse - Purpose: Nothing more is needed
                return Err(A::Error::custom("repeated key"));
            }
            // Read the value strictly - Purpose: Nested objects are checked too
            let value = access.next_value_seed(self)?;
            // Keep the pair - Purpose: Build the object
            object.insert(key, value);
        }
        // Return the object - Purpose: Finished value
        Ok(Value::Object(object))
    }
}

// Define a function called strict_json_is_positional - Purpose: Find a list written where an object is meant
pub fn strict_json_is_positional(value: &Value, key: &str) -> bool {
    // Choose by the kind of value - Purpose: Only lists and objects matter
    match value {
        // Arm for a list - Purpose: Lists belong only under these names
        Value::Array(members) => match key {
            // Arm for a list of objects - Purpose: Every member must be an object
            "preprocessing_artifacts" | "dependencies" | "steps" | "entries" => members.iter().any(|member| !member.is_object() || strict_json_is_positional(member, "")),
            // Arm for the list of hashes - Purpose: Its members are checked by type
            "accepted_feature_schema_hashes" => false,
            // Arm for any other place - Purpose: The list stands where an object or a simple value belongs
            _ => true,
        },
        // Arm for an object - Purpose: Look at each field
        Value::Object(object) => object.iter().any(|(name, member)| strict_json_is_positional(member, name)),
        // Arm for a simple value - Purpose: Nothing to find
        _ => false,
    }
}

// Define a function called strict_json_parse with bytes - Purpose: Parse one document and refuse repeated keys
pub fn strict_json_parse(bytes: &[u8]) -> Outcome<Value> {
    // Make the note - Purpose: Empty until a key repeats
    let repeated = RefCell::new(None);
    // Make the parser - Purpose: It limits nesting depth by itself
    let mut parser = serde_json::Deserializer::from_slice(bytes);
    // Walk the document and require its end - Purpose: One document and nothing after it
    let parsed = StrictSeed { repeated: &repeated }.deserialize(&mut parser).and_then(|value| parser.end().map(|()| value));
    // Choose by the result - Purpose: Name the right kind of failure
    match parsed {
        // Arm for success - Purpose: Hand back the value
        Ok(value) => Ok(value),
        // Arm for failure - Purpose: A repeat is a schema error and anything else is unreadable input
        Err(problem) => match repeated.into_inner() {
            // Arm for a repeated key - Purpose: Name the key and the place
            Some(key) => Err(error_model_schema(&format!("repeated key {key:?} at line {} column {}", problem.line(), problem.column()))),
            // Arm for bad text - Purpose: Say why it cannot be read
            None => Err(error_model_input(&format!("not readable JSON: {problem}"))),
        },
    }
}
