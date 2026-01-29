use crate::Executor;
use anyhow::{Context, Result, bail};
use std::env;
use which::which;

pub(crate) type BuiltinFn = fn(&mut Executor, &[String]) -> Result<i32>;

pub(crate) fn builtin_true(_: &mut Executor, _: &[String]) -> Result<i32> {
    Ok(0)
}

pub(crate) fn builtin_false(_: &mut Executor, _: &[String]) -> Result<i32> {
    Ok(1)
}

pub(crate) fn builtin_exit(_: &mut Executor, args: &[String]) -> Result<i32> {
    let code = args.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    Ok(code + 1000)
}

pub(crate) fn builtin_wait(executor: &mut Executor, _: &[String]) -> Result<i32> {
    executor.wait_for_jobs()?;
    Ok(0)
}

pub(crate) fn builtin_cd(_: &mut Executor, args: &[String]) -> Result<i32> {
    // Determine the target path
    let target = if let Some(arg) = args.first() {
        if arg == "-" {
            match env::var("OLDPWD").ok() {
                Some(p) => p,
                None => {
                    bail!("cd: $OLDPWD not set");
                }
            }
        } else {
            arg.clone()
        }
    } else {
        match env::var("HOME").ok() {
            Some(h) => h,
            None => {
                bail!("cd: $HOME not set");
            }
        }
    };

    let old_dir = env::current_dir().ok();

    if let Err(e) = env::set_current_dir(&target) {
        bail!("cd: {}: {}", target, e);
    }

    let new_dir = env::current_dir().ok();
    if let (Some(old), Some(new)) = (old_dir, new_dir)
        && old != new {
            unsafe {
                env::set_var("OLDPWD", old);
            }
        }

    Ok(0)
}

pub(crate) fn builtin_which(_: &mut Executor, args: &[String]) -> Result<i32> {
    println!(
        "{}",
        which(args.first().context("Insufficient arguments!")?)?.display()
    );
    Ok(1)
}

pub(crate) fn builtin_set(_: &mut Executor, args: &[String]) -> Result<i32> {
    if args.len() < 3 {
        bail!("Insufficient arguments!");
    }

    if args[1] != "=" {
        bail!("Invalid Syntax!");
    }

    if args[0].contains('\0') || args[2].contains('\0') {
        bail!("Invalid key, value pair!");
    }

    if args[0].contains('=') {
        bail!("Invalid key!");
    }

    unsafe {
        env::set_var(&args[0], &args[2]);
    }

    Ok(0)
}

pub(crate) fn builtin_unset(_: &mut Executor, args: &[String]) -> Result<i32> {
    unsafe {
        env::remove_var(args.first().context("Enter the variable name to unset.")?);
    }
    Ok(0)
}
