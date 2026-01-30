use chrono::Local;
use miette::Diagnostic;
use nix::libc;
use std::env;
use thiserror::Error;

pub fn expand_prompt(prompt: &str, last_exit_code: &i32) -> Result<String, PromptStringError> {
    // TODO: Remove whoami crate dependency
    let username = whoami::username();
    let hostname_full = whoami::hostname();
    let hostname_short = hostname_full
        .split('.')
        .next()
        .unwrap_or(&hostname_full)
        .to_string();

    let cwd = env::current_dir()?;
    let cwd_str = cwd.to_string_lossy().to_string();

    let home = env::var("HOME").ok();
    let cwd_tilde = if let Some(h) = home {
        if cwd_str.starts_with(&h) {
            format!("~{}", &cwd_str[h.len()..])
        } else {
            cwd_str
        }
    } else {
        cwd_str
    };

    let cwd_base = cwd
        .file_name()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or("/".into());

    let is_root = unsafe { libc::geteuid() == 0 };

    let mut pass1 = String::new();
    let mut chars = prompt.chars().peekable();

    while let Some(c) = chars.next() {
        if c != '\\' {
            pass1.push(c);
            continue;
        }

        match chars.next() {
            Some('\\') => pass1.push('\\'),
            Some('e') => pass1.push('\x1b'),
            Some('0') => {
                let mut val: u8 = 0;
                for _ in 0..3 {
                    if let Some(d) = chars.peek().and_then(|c| c.to_digit(8)) {
                        chars.next();
                        val = val * 8 + d as u8;
                    } else {
                        break;
                    }
                }
                pass1.push(val as char);
            }
            Some(other) => {
                pass1.push('\\');
                pass1.push(other);
            }
            None => pass1.push('\\'),
        }
    }

    let mut out = String::new();
    let mut chars = pass1.chars().peekable();

    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }

        match chars.next() {
            // Standard whitespace and control characters
            Some('n') => out.push('\n'),   // Line feed
            Some('r') => out.push('\r'),   // Carriage return
            Some('a') => out.push('\x07'), // Terminal bell

            // Non-printing character delimiters
            // Used to ignore ANSI color codes
            // when calculating cursor position and line wrapping.
            Some('[') => out.push('\x01'), // Start of non-printing sequence
            Some(']') => out.push('\x02'), // End of non-printing sequence

            // Identity information
            Some('u') => out.push_str(&username),
            Some('h') => out.push_str(&hostname_short), // Hostname up to the first '.'
            Some('H') => out.push_str(&hostname_full),  // Full hostname

            // Path and Directory information
            Some('w') => out.push_str(&cwd_tilde), // Full path with ~ for home
            Some('W') => out.push_str(&cwd_base),  // Basename of the current directory

            // Status and Permissions
            Some('?') => out.push_str(&last_exit_code.to_string()), // Exit code of previous command
            Some('$') => out.push(if is_root { '#' } else { '$' }), // UID-based prompt character

            // Date and Time Information
            Some('t') => {
                let now = Local::now();
                out.push_str(&now.format("%H:%M:%S").to_string());
            }
            Some('d') => {
                let now = Local::now();
                out.push_str(&now.format("%a %b %d").to_string());
            }

            // Current Version of the Shell
            Some('v') => out.push_str(env!("CARGO_PKG_VERSION")),

            // Fallback for unrecognized escapes: treat as literal backslash
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }

    Ok(out)
}

/// Error enum for errors encountered while processing the prompt string.
#[derive(Error, Debug, Diagnostic)]
pub enum PromptStringError {
    /// Errors indicating failure of getting the current working directory.
    #[error("failed to get current working directory")]
    #[diagnostic(
        code(shell::prompt::cwd_unavailable),
        help("Does the current working directory still exist and is readable?")
    )]
    CwdError(#[from] std::io::Error),

    /// Errors indicating unset environment variables.
    #[error("environment variable not found: {0}")]
    #[diagnostic(
        code(shell::prompt::env_missing),
        help("Make sure that the environment variable {0} is set.")
    )]
    EnvVarMissing(String),

    /// Errors indicating invalid prompt string.
    #[error("invalid octal escape sequence in prompt")]
    #[diagnostic(
        code(shell::prompt::invalid_octal),
        help("Make sure your prompt string is a valid UTF-8 with valid escape sequences.")
    )]
    InvalidOctal,
}
