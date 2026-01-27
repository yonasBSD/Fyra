use anyhow::Result;
use fyra::Shell;

fn run(shell: &mut Shell) -> Result<()> {
    let inp = shell.read_input()?;
    shell.run(&inp)?;

    Ok(())
}

fn main() -> Result<()> {
    let mut shell = Shell::new()?;
    loop {
        if let Err(e) = run(&mut shell) {
            eprintln!("{}", e);
        }
    }
}
