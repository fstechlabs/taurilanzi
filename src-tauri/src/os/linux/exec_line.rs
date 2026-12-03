//! The `Exec` line of the desktop files the app writes.

/// A quoted argument of an `Exec` line: quotes, backquotes, dollars and backslashes escaped with
/// a backslash, itself written twice as every backslash in the file; percents doubled.
pub fn exec_argument(argument: &str) -> String {
    let mut quoted = String::from("\"");
    for c in argument.chars() {
        match c {
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(c);
            }
            '\\' => quoted.push_str("\\\\\\\\"),
            '%' => quoted.push_str("%%"),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_what_the_exec_line_reads_as_its_own() {
        assert_eq!(exec_argument("a$b%"), "\"a\\\\$b%%\"");
        assert_eq!(exec_argument("/home/a/My Apps/x"), "\"/home/a/My Apps/x\"");
    }
}
