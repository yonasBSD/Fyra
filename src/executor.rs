use crate::Shell;
use anyhow::{Context, Result};
use std::process::{Command, ExitStatus, Stdio};

impl Shell {
    /// Runs a command and returns its exit status code.
    ///
    /// # Error
    /// Returns an error if the command fails to execute.
    ///
    /// # Example
    /// ```
    /// use fyra::Shell;
    /// let shell = Shell::default();
    /// shell.run("pwd");
    /// ```
    pub fn run(&self, inp: &str) -> Result<Option<ExitStatus>> {
        if inp.trim().is_empty() {
            return Ok(None);
        }

        Ok(Some(
            Command::new(inp)
                .stdout(Stdio::inherit())
                .stdin(Stdio::inherit())
                .stderr(Stdio::inherit())
                .status()
                .context(format!("Failed to execute {}", inp))?,
        ))
    }
}
