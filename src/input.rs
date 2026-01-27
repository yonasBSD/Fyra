use crate::Shell;
use anyhow::{Context, Result};
use std::io::{self, Write};

/// Reads the input from user and return as a String.
///
/// # Error
/// Returns an error if stdin is unavailable or read operation fails.
///
/// # Example
/// ```no_run
/// use fyra::input;
/// let input = input::read_input();
/// println!("Your input is: {}", input);
/// ```
pub fn read_input() -> Result<String> {
    let mut inp = String::new();

    io::stdin()
        .read_line(&mut inp)
        .context("Failed to read input")?;
    Ok(String::from(inp.trim()))
}

impl Shell {
    /// Process and display the prompt string to the user.
    ///
    /// # Example
    /// ```
    /// use fyra::Shell;
    /// let shell = Shell::default();
    /// shell.process_ps1().unwrap();
    /// ```
    pub fn process_ps1(&self) -> Result<()> {
        print!("{}", self.config.ps1);
        io::stdout().flush()?;
        Ok(())
    }
}
