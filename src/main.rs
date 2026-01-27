use anyhow::Result;
use fyra::{Shell, input};

fn run() -> Result<()> {
    let shell = Shell::default();

    shell.process_ps1()?;
    let inp = input::read_input()?;
    shell.run(&inp)?;

    Ok(())
}

fn main() -> Result<()> {
    loop {
        if let Err(e) = run() {
            eprintln!("{}", e);
        }
    }
}
