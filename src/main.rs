use anyhow::Result;
use fyra::Shell;

fn run(shell: &mut Shell) -> Result<i32> {
    let inp = shell.read_input()?;
    let exit_code = shell.run(&inp)?.unwrap_or(0);

    Ok(exit_code)
}

fn main() -> Result<()> {
    let mut shell = Shell::new()?;
    loop {
        match run(&mut shell) {
            Ok(exit_code) => {
                if exit_code >= 1000 {
                    // Exit code >= 1000 signifies an "exit" request for our shell
                    std::process::exit(exit_code - 1000);
                }
            }
            Err(err) => {
                eprintln!("{}", err);
            }
        }
    }
}
