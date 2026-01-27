use crate::Shell;
use anyhow::{Context, Result};
use crossterm::terminal;
use rustyline::error::ReadlineError;
use std::io::{self, Write};

impl Shell {
    /// Reads the input from user and returns it as a String.
    ///
    /// # Error
    /// Returns an error if stdin is unavailable or read operation fails.
    ///
    /// # Example
    /// ```no_run
    /// use fyra::Shell;
    /// let shell = Shell::new();
    /// let input = shell::read_input()?;
    /// println!("Your input is: {}", input);
    /// ```
    pub fn read_input(&mut self) -> Result<String> {
        Self::ensure_newline();

        let _ = io::stdout().flush();
        let readline = self
            .editor
            .readline(&self.process_ps1().context("Invalid PS1!")?);

        match readline {
            Ok(line) => {
                return Ok(line);
            }
            Err(ReadlineError::Interrupted) => {
                println!("^C");
                Ok(String::new())
            }
            Err(ReadlineError::Eof) => {
                println!("Exiting...");
                std::process::exit(0);
            }
            Err(err) => Err(err.into()),
        }
    }

    fn process_ps1(&self) -> Result<String> {
        Ok(format!("{}", self.config.ps1))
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
}
