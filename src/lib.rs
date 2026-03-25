//! # Fyra
//!
//! Fyra (Fire + Lyra) is a masterfully crafted shell designed for a quality experience.
//! It combines the safety of Rust with a feature-rich environment.
//!
//! ## Quick Start
//! ```no_run
//! use fyra::Shell;
//!
//! fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let mut shell = Shell::new()?;
//!     let inp = shell.read_input()?;
//!     shell.run(&inp)?;
//!     Ok(())
//! }
//! ```

mod execution;
mod input;

pub use execution::{BuiltinFnError, ExecutionError, PreprocessError};
pub use input::InputError;

use execution::Executor;
use miette::{Diagnostic, Result};
use rustyline::{
    Config as RustyConfig, DefaultEditor, EditMode as RustyEditMode, config::Configurer,
};
use smart_default::SmartDefault as Default;
use thiserror::Error;

/// Editing mode setting for the shell.
///
/// Default: `EditMode::Emacs`
#[derive(Clone, Copy, Default)]
pub enum EditMode {
    /// Emacs-like bindings for the shell (Default).
    #[default]
    Emacs,
    /// Vi-like bindings for the shell.
    Vi,
}

/// Configuration settings for the Shell.
#[derive(Clone, Default)]
pub struct ShellConfig {
    /// The prompt string of the shell.
    #[default(r"\[\e[31m\][\[\e[m\]\[\e[38;5;172m\]\u\[\e[m\]@\[\e[38;5;153m\]\h\[\e[m\] \[\e[38;5;214m\]\W\[\e[m\]\[\e[31m\]]\[\e[m\]\\$ ")]
    pub ps1: String,

    /// The maximum number of entries to store in history.
    #[default(1000)]
    pub history_size: usize,

    /// The edit mode for shell inputs.
    ///
    /// Default: `EditMode::default()`
    pub edit_mode: EditMode,
}

/// The actual struct for the [Shell].
///
/// # Example:
/// ```no_run  
/// use fyra::Shell;
///
/// let shell = Shell::new()?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Shell {
    config: ShellConfig,
    editor: DefaultEditor,
    last_exit_code: i32,
    executor: Executor,
}

impl Shell {
    /// Creates a new instance of the [Shell]
    /// with the default config values.
    ///
    /// # Example:
    /// ```no_run
    /// use fyra::Shell;
    /// let shell = Shell::new()?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn new() -> Result<Self, input::get::InputError> {
        let config = ShellConfig::default();
        let editor_config = RustyConfig::builder()
            .edit_mode(get_editmode(&config.edit_mode))
            .max_history_size(config.history_size)?
            .history_ignore_space(true)
            .auto_add_history(true)
            .build();

        let editor = DefaultEditor::with_config(editor_config)?;
        Ok(Shell {
            config,
            editor,
            last_exit_code: 0,
            executor: Executor::new(),
        })
    }

    /// Instanciates the [Shell] with a custom config.
    ///
    /// # Example
    /// ```no_run
    /// use fyra::{Shell, ShellConfig};
    /// let config = ShellConfig {
    ///     ps1: String::from("> "),
    ///     ..ShellConfig::default()
    /// };
    /// let shell = Shell::new()?.with_config(config);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn with_config(mut self, config: ShellConfig) -> Self {
        self.config = config;
        self.editor
            .set_edit_mode(get_editmode(&self.config.edit_mode));

        self
    }

    /// Executes a particular command.
    ///
    /// # Error
    /// Returns an error if the input is invalid or
    /// command fails to run
    ///
    /// # Example
    /// ```no_run
    /// use fyra::Shell;
    /// let mut shell = Shell::new()?;
    /// let inp = "echo 'Hello World!'";
    /// shell.run(&inp)?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn run(&mut self, inp: &str) -> Result<Option<i32>, ShellError> {
        self.executor.poll_jobs()?;
        let ast = execution::preprocess(inp)?;

        let Some(ast) = ast else {
            return Ok(None);
        };

        let exit_code = self.executor.execute(ast)?;

        self.last_exit_code = exit_code;
        Ok(Some(exit_code))
    }
}

fn get_editmode(edit_mode: &EditMode) -> RustyEditMode {
    match edit_mode {
        EditMode::Vi => RustyEditMode::Vi,
        EditMode::Emacs => RustyEditMode::Emacs,
    }
}

/// The top level error type for the Shell.
///
/// This enum aggregates errors from different stages of Shell lifecycle:
/// reading input, preprocessing input and execution
#[derive(Error, Diagnostic, Debug)]
pub enum ShellError {
    /// Errors encountered while reading the input.
    #[error(transparent)]
    #[diagnostic(transparent)]
    InputError(#[from] InputError),

    /// Errors encountered while preprocessing (parsing, expanding env, etc) the input.
    #[error(transparent)]
    #[diagnostic(transparent)]
    PreprocessError(#[from] PreprocessError),

    /// Errors encountered during execution.
    #[error(transparent)]
    #[diagnostic(transparent)]
    ExecutionError(#[from] ExecutionError),

    /// Errors encountered while executing builtin commands.
    #[error(transparent)]
    #[diagnostic(transparent)]
    BuiltinFnError(#[from] BuiltinFnError),
}
