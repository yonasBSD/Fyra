//! # Fyra
//!
//! Fyra (Fire + Lyra) is a masterfully crafted shell designed for a quality experience.
//! It combines the safety of Rust with a feature-rich environment.
//!
//! ## Quick Start
//! ```no_run
//! use fyra::{Shell, Config};
//!
//! fn main() -> anyhow::Result<()> {
//!     let shell = Shell::default();
//!     shell.process_ps1()?;
//!     let inp = input::read_input()?;
//!     shell.run(&inp)?;
//! }
//! ```

mod executor;
pub mod input;

use smart_default::SmartDefault as Default;

/// Editing mode setting for the shell.
#[derive(Clone, Default)]
pub enum EditMode {
    #[default]
    Emacs,
    Vim,
}

/// Configuration settings for the Shell.
#[derive(Clone, Default)]
pub struct Config {
    /// The prompt string of the shell.
    /// Default: `"$ "`
    #[default("$ ")]
    pub ps1: String,

    /// The maximum number of entries to store in history.
    #[default(1000)]
    pub history_size: usize,

    /// The edit mode for shell inputs.
    ///
    /// Default: `EditMode::default()`
    pub edit_mode: EditMode,
}

/// The actual struct for the Shell.
///
/// # Example:
/// ```
/// let shell = Shell::default();
/// ```
#[derive(Clone, Default)]
pub struct Shell {
    config: Config,
}

impl Shell {
    /// Creates a new instance of the shell
    /// with non-default config values.
    ///
    /// # Example:
    /// ```
    /// use fyra::{Config, EditMode, Shell};
    /// let config = Config {
    ///     ps1: String::from("> "),
    ///     ..Config::default()
    /// };
    /// let shell = Shell::new(config);
    /// ```
    pub fn new(config: Config) -> Self {
        Shell { config }
    }
}
