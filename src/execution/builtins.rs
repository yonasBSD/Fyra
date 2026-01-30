use crate::Executor;
use miette::{Diagnostic, SourceSpan};
use std::env;
use thiserror::Error;
use which::which;

// Fn signature for all the builtin functions
pub(crate) type BuiltinFn = fn(&mut Executor, &[String], String) -> Result<i32, BuiltinFnError>;

pub(crate) fn builtin_true(
    _: &mut Executor,
    _: &[String],
    _: String,
) -> Result<i32, BuiltinFnError> {
    Ok(0)
}

pub(crate) fn builtin_false(
    _: &mut Executor,
    _: &[String],
    _: String,
) -> Result<i32, BuiltinFnError> {
    Ok(1)
}

pub(crate) fn builtin_exit(
    _: &mut Executor,
    args: &[String],
    _: String,
) -> Result<i32, BuiltinFnError> {
    let code = args.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    Ok(code + 1000) // Signals >= 1000 signifies a call to exit in our Shell
}

pub(crate) fn builtin_wait(
    executor: &mut Executor,
    _: &[String],
    _: String,
) -> Result<i32, BuiltinFnError> {
    executor
        .wait_for_jobs()
        .map_err(|e| BuiltinFnError::GenericError(e.to_string()))?;
    Ok(0)
}

pub(crate) fn builtin_cd(
    _: &mut Executor,
    args: &[String],
    _: String,
) -> Result<i32, BuiltinFnError> {
    let target = if let Some(arg) = args.first() {
        if arg == "-" {
            env::var("OLDPWD")
                .map_err(|_| BuiltinFnError::EnvVarNotSet("cd".into(), "OLDPWD".into()))?
        } else {
            arg.clone()
        }
    } else {
        env::var("HOME").map_err(|_| BuiltinFnError::EnvVarNotSet("cd".into(), "HOME".into()))?
    };

    let old_dir = env::current_dir().ok();

    env::set_current_dir(&target)
        .map_err(|e| BuiltinFnError::GenericError(format!("cd: {}: {}", target, e)))?;

    if let (Some(old), Ok(new)) = (old_dir, env::current_dir()) {
        if old != new {
            unsafe {
                env::set_var("OLDPWD", old);
            }
        }
    }
    Ok(0)
}

pub(crate) fn builtin_which(
    _: &mut Executor,
    args: &[String],
    _: String,
) -> Result<i32, BuiltinFnError> {
    let cmd = args
        .first()
        .ok_or(BuiltinFnError::InsufficientArguments(0, 1))?;
    println!("{}", which(cmd)?.display());
    Ok(0)
}

pub(crate) fn builtin_set(
    _: &mut Executor,
    args: &[String],
    src: String,
) -> Result<i32, BuiltinFnError> {
    if args.len() < 3 {
        return Err(BuiltinFnError::InsufficientArguments(args.len() as i32, 3));
    }

    // Find where the '=' should be
    if args[1] != "=" {
        let offset = src.find(&args[0]).unwrap_or(0) + args[0].len() + 1;
        return Err(BuiltinFnError::InvalidSyntax {
            src,
            at: (offset, 1).into(),
            expected: '=',
            key: "var".to_string(),
            value: "value".to_string(),
        });
    }

    let key = &args[0];
    let val = &args[2];

    if key.contains('\0') || val.contains('\0') {
        return Err(BuiltinFnError::InvalidKeyValuePair(
            key.clone(),
            val.clone(),
        ));
    }

    if key.contains('=') {
        return Err(BuiltinFnError::InvalidKey(key.clone()));
    }

    unsafe {
        env::set_var(key, val);
    }
    Ok(0)
}

pub(crate) fn builtin_unset(
    _: &mut Executor,
    args: &[String],
    _: String,
) -> Result<i32, BuiltinFnError> {
    let key = args
        .first()
        .ok_or(BuiltinFnError::MissingKey("variable name".into()))?;
    unsafe {
        env::remove_var(key);
    }
    Ok(0)
}

/// Error enum for errors encountered while executing builtin commands.
#[derive(Error, Diagnostic, Debug)]
pub enum BuiltinFnError {
    /// Errors encountered due to use of invalid syntax.
    #[error("invalid syntax")]
    #[diagnostic(
        code(shell::builtins::invalid_syntax),
        help("Usage: set <{key}> = <{value}>")
    )]
    InvalidSyntax {
        #[source_code]
        src: String,
        #[label("expected '{expected}' here")]
        at: SourceSpan,
        expected: char,
        key: String,
        value: String,
    },

    /// Errors enocuntered due to unset environment variables.
    #[error("{0}: ${1} not set")]
    #[diagnostic(code(shell::builtins::env_var_missing))]
    EnvVarNotSet(String, String),

    /// Errors encountered due to insufficient number of arguments passed.
    #[error("insufficient arguments: expected {1}, found {0}")]
    #[diagnostic(code(shell::builtins::insufficient_args))]
    InsufficientArguments(i32, i32),

    /// Errors encountered due to invalid key/value pair passed.
    #[error("invalid key/value pair: {0}, {1}")]
    #[diagnostic(code(shell::builtins::invalid_kv_pair))]
    InvalidKeyValuePair(String, String),

    /// Errors encountered due to invalid key.
    #[error("invalid key: {0}")]
    #[diagnostic(code(shell::builtins::invalid_key))]
    InvalidKey(String),

    /// Errors encountered due to invalid value of a key.
    #[error("invalid value: {0}")]
    #[diagnostic(code(shell::builtins::invalid_value))]
    InvalidValue(String),

    /// Errors encountered due to a missing key.
    #[error("missing key: {0}")]
    #[diagnostic(code(shell::builtins::missing_key))]
    MissingKey(String),

    /// Errors encountered due to the builtin 'which' command.
    #[error(transparent)]
    #[diagnostic(code(shell::builtins::which))]
    WhichError(#[from] which::Error),

    /// Generic errors.
    #[error("{0}")]
    GenericError(String),
}
