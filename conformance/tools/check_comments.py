# Import the file finder - Purpose: Visit every source file
import pathlib
# Import the exit function - Purpose: Fail when a line lacks a comment
import sys

# Name the repository root - Purpose: Two folders above this file
root = pathlib.Path(__file__).resolve().parents[2]
# Start the list of problems - Purpose: Report them all
problems = []
# Start the count of code lines - Purpose: Report what was checked
checked = 0
# Loop over the Rust files of the library, program and tests - Purpose: All code
for path in sorted([*root.glob("src/**/*.rs"), *root.glob("tests/**/*.rs")]):
    # Read the lines - Purpose: Look at each with the one above
    lines = path.read_text().splitlines()
    # Loop over the lines - Purpose: Find code lines
    for number, line in enumerate(lines):
        # Strip the indentation - Purpose: Judge the content
        text = line.strip()
        # Skip blank lines, comments and closing delimiters - Purpose: These are exempt
        if not text or text.startswith("//") or not text.strip("}])>;,?"):
            # Go on - Purpose: Nothing to check
            continue
        # Count the line - Purpose: For the summary
        checked += 1
        # Take the line above - Purpose: It must be the comment
        above = lines[number - 1] if number else ""
        # Judge it - Purpose: A comment with a purpose at the same indentation
        if not above.strip().startswith("//") or " - Purpose: " not in above or len(above) - len(above.lstrip()) != len(line) - len(line.lstrip()):
            # Keep the problem - Purpose: Name the place
            problems.append(f"{path.relative_to(root)}:{number + 1}: {text[:80]}")
# Print the problems - Purpose: So they can be fixed
print("\n".join(problems))
# Print the summary - Purpose: The measured result
print(f"{checked} code lines checked, {len(problems)} without a matching comment")
# Exit with failure when any remain - Purpose: Usable as a check
sys.exit(1 if problems else 0)
