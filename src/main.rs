use anyhow::Result;
use fyra::Shell;

fn run(shell: &mut Shell) -> Result<bool> {
    let inp = shell.read_input()?;
    let exit_code = shell.run(&inp)?.unwrap_or(0);

    // Exit code >= 1000 signifies an "exit" request for our shell
    Ok(exit_code < 1000)
}

fn main() -> Result<()> {
    let mut shell = Shell::new()?;
    loop {
        match run(&mut shell) {
            Ok(should_continue) => {
                if !should_continue {
                    break Ok(());
                }
            }
            Err(err) => {
                eprintln!("{}", err);
            }
        }
    }
}
