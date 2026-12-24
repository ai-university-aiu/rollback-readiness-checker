// Define the clock boundary - Purpose: Tests can replace the real clock
pub trait Clock {
    // Declare the reading - Purpose: Seconds since 1970 in Coordinated Universal Time
    fn clock_now_seconds(&self) -> i64;
}

// Define the real clock - Purpose: Used by the program
pub struct SystemClock;

// Implement the clock for the computer - Purpose: Read the system time
impl Clock for SystemClock {
    // Define the reading - Purpose: Whole seconds since 1970
    fn clock_now_seconds(&self) -> i64 {
        // Measure from 1970, or zero for a clock set earlier - Purpose: Never fail
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs() as i64)
    }
}

// Define a clock that does not move - Purpose: Repeatable tests
pub struct FixedClock(pub i64);

// Implement the clock for the fixed value - Purpose: Return what was given
impl Clock for FixedClock {
    // Define the reading - Purpose: The stored number
    fn clock_now_seconds(&self) -> i64 {
        // Return it - Purpose: No real time involved
        self.0
    }
}

// Define a function called time_stamp_days_from_date - Purpose: Count days since 1970 for a calendar date
fn time_stamp_days_from_date(year: i64, month: i64, day: i64) -> i64 {
    // Count years from March - Purpose: The leap day then falls at the end of a year
    let shifted = if month <= 2 { year - 1 } else { year };
    // Find the block of 400 years - Purpose: The calendar repeats in such blocks
    let era = shifted.div_euclid(400);
    // Find the year inside the block - Purpose: Between 0 and 399
    let year_of_era = shifted.rem_euclid(400);
    // Count days inside the shifted year - Purpose: Month lengths follow a fixed pattern from March
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    // Count days inside the block - Purpose: Add the leap days
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    // Move the zero point to 1970 - Purpose: The usual epoch
    era * 146_097 + day_of_era - 719_468
}

// Define a function called time_stamp_date_from_days - Purpose: Turn a day count back into a calendar date
fn time_stamp_date_from_days(days: i64) -> (i64, i64, i64) {
    // Move the zero point to a March first - Purpose: Match the counting above
    let shifted = days + 719_468;
    // Find the block of 400 years - Purpose: Each has 146097 days
    let era = shifted.div_euclid(146_097);
    // Find the day inside the block - Purpose: The remainder
    let day_of_era = shifted.rem_euclid(146_097);
    // Find the year inside the block - Purpose: Remove the leap days before dividing
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    // Find the day inside the shifted year - Purpose: Subtract the whole years
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // Find the month counted from March - Purpose: Use the fixed pattern
    let march_month = (5 * day_of_year + 2) / 153;
    // Find the day of the month - Purpose: What is left
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    // Find the usual month number - Purpose: January is one
    let month = if march_month < 10 { march_month + 3 } else { march_month - 9 };
    // Return year, month and day - Purpose: January and February belong to the next year
    (era * 400 + year_of_era + if month <= 2 { 1 } else { 0 }, month, day)
}

// Define a function called time_stamp_parse with text - Purpose: Read the one accepted time form
pub fn time_stamp_parse(text: &str) -> Option<i64> {
    // Look at the bytes - Purpose: The form has fixed positions
    let bytes = text.as_bytes();
    // Name the expected shape - Purpose: Zeros stand for digits
    let shape = b"0000-00-00T00:00:00Z";
    // Conditional block: the shape differs - Purpose: Refuse anything else
    if bytes.len() != shape.len() || !bytes.iter().zip(shape).all(|(found, wanted)| if *wanted == b'0' { found.is_ascii_digit() } else { found == wanted }) {
        // Report failure - Purpose: No guessing
        return None;
    }
    // Define the number reader - Purpose: Read the digits of one field
    let field = |from: usize, to: usize| bytes[from..to].iter().fold(0i64, |total, digit| total * 10 + i64::from(digit - b'0'));
    // Read the six fields - Purpose: Year to second
    let (year, month, day, hour, minute, second) = (field(0, 4), field(5, 7), field(8, 10), field(11, 13), field(14, 16), field(17, 19));
    // Count the days - Purpose: Needed for the total
    let days = time_stamp_days_from_date(year, month, day);
    // Conditional block: a field is out of range - Purpose: A date must survive the round trip
    if hour > 23 || minute > 59 || second > 59 || time_stamp_date_from_days(days) != (year, month, day) {
        // Report failure - Purpose: The date does not exist
        return None;
    }
    // Return the seconds - Purpose: Days and time of day together
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second)
}

// Define a function called time_stamp_write with seconds - Purpose: Write a time in the accepted form
pub fn time_stamp_write(seconds: i64) -> String {
    // Split off the date - Purpose: Whole days since 1970
    let (year, month, day) = time_stamp_date_from_days(seconds.div_euclid(86_400));
    // Split off the time of day - Purpose: The remainder
    let rest = seconds.rem_euclid(86_400);
    // Format the text - Purpose: The fixed form
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3_600, rest / 60 % 60, rest % 60)
}
