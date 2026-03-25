use crate::Shell;
use crate::input::prompt;
use crossterm::terminal;
use miette::Diagnostic;
use owo_colors::OwoColorize;
use rustyline::error::ReadlineError;
use std::io::{self, Write};
use thiserror::Error;

impl Shell {
    /// Reads the input from user and returns it as a String.
    ///
    /// # Error
    /// Returns an error if stdin is unavailable or read operation fails.
    ///
    /// # Example
    /// ```no_run
    /// use fyra::Shell;
    /// let mut shell = Shell::new()?;
    /// let input = shell.read_input()?;
    /// println!("Your input is: {}", input);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn read_input(&mut self) -> Result<String, InputError> {
        ensure_newline();

        let _ = io::stdout().flush();

        let ps1 = std::env::var("PS1").unwrap_or_else(|_| self.config.ps1.clone());
        let expanded_prompt = prompt::expand_prompt(&ps1, &self.last_exit_code)?;
        let readline = self.editor.readline(&expanded_prompt);

        match readline {
            Ok(line) => Ok(line),
            Err(ReadlineError::Interrupted) => {
                println!("{}", "^C".green().bold());
                Ok(String::new())
            }
            Err(ReadlineError::Eof) => {
                println!("{}", "Exiting...".red().bold());
                std::process::exit(0);
            }
            Err(err) => Err(err.into()),
        }
    }
}

fn ensure_newline() {
    if let Ok((cols, _)) = terminal::size() {
        let mut stdout = io::stdout();

        // 1. Print the '⏎' symbol in inverted colors
        // 2. Pad with (width - 1) spaces to force a wrap
        // 3. Carriage return to start of next line
        // 4. Clear the line we just landed on
        let _ = write!(
            stdout,
            "\x1b[7m⏎\x1b[0m{:space$}\r\x1b[K",
            "",
            space = (cols as usize).saturating_sub(1)
        );
        let _ = stdout.flush();
    }
}

/// Error enum for errors encountered during input.
#[derive(Error, Debug, Diagnostic)]
pub enum InputError {
    /// Errors encountered while reading the input.
    #[error("io error: {0}")]
    #[diagnostic(code(shell::input_error))]
    ReadlineError(#[from] ReadlineError),

    /// Errors encountered while processing the prompt string.
    #[error(transparent)]
    #[diagnostic(transparent)]
    PromptStringError(#[from] super::prompt::PromptStringError),
}
