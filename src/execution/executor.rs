use crate::execution::builtins::*;
use brush_parser::ast::{
    AndOrList, Command, CommandPrefixOrSuffixItem, CompoundListItem, Program, SeparatorOperator,
    SimpleCommand, Word,
};
use miette::Diagnostic;
use std::collections::HashMap;
use std::process::{Child, Command as ProcessCommand, Stdio};
use std::thread::{self, JoinHandle};
use thiserror::Error;

type Result<T> = std::result::Result<T, ExecutionError>;

enum SpawnedProcess {
    External(Child),
    Builtin(i32),
}

struct BackgroundJob {
    handle: JoinHandle<i32>,
    _command: String,
}

pub(crate) struct Executor {
    builtins: HashMap<String, BuiltinFn>,
    last_exit_code: i32,
    background_jobs: HashMap<usize, BackgroundJob>,
    next_job_id: usize,
}

impl Executor {
    pub(crate) fn new() -> Self {
        let builtins: HashMap<String, BuiltinFn> = HashMap::from([
            ("true".to_string(), builtin_true as BuiltinFn),
            ("false".to_string(), builtin_false as BuiltinFn),
            ("exit".to_string(), builtin_exit as BuiltinFn),
            ("wait".to_string(), builtin_wait as BuiltinFn),
            ("cd".to_string(), builtin_cd as BuiltinFn),
            ("which".to_string(), builtin_which as BuiltinFn),
            ("set".to_string(), builtin_set as BuiltinFn),
            ("unset".to_string(), builtin_unset as BuiltinFn),
        ]);

        Self {
            builtins,
            last_exit_code: 0,
            background_jobs: HashMap::new(),
            next_job_id: 0,
        }
    }

    pub(crate) fn execute(&mut self, program: Program) -> Result<i32> {
        for command in program.complete_commands {
            self.last_exit_code = self.execute_compound_list(command)?;
        }
        Ok(self.last_exit_code)
    }

    fn execute_compound_list(&mut self, list: brush_parser::ast::CompoundList) -> Result<i32> {
        let mut result = 0;
        for item in list.0 {
            let CompoundListItem(and_or, sep) = item;

            match sep {
                SeparatorOperator::Async => {
                    let job_id = self.spawn_background_job(and_or.clone())?;
                    if self.is_interactive() {
                        println!("[{}] {}", job_id, and_or);
                    }

                    result = 0;
                }
                SeparatorOperator::Sequence => {
                    result = self.execute_and_or_list(and_or)?;
                }
            }
        }
        Ok(result)
    }

    fn spawn_background_job(&mut self, and_or: AndOrList) -> Result<usize> {
        let job_id = self.next_job_id;
        self.next_job_id += 1;

        let command = and_or.to_string();

        let handle = thread::spawn(move || {
            let mut bg_executor = Executor::new();
            bg_executor.execute_and_or_list(and_or).unwrap_or(1)
        });

        let job = BackgroundJob {
            handle,
            _command: command,
        };

        self.background_jobs.insert(job_id, job);
        Ok(job_id)
    }

    pub(crate) fn wait_for_jobs(&mut self) -> Result<()> {
        let is_interactive = self.is_interactive();

        for (job_id, job) in self.background_jobs.drain() {
            match job.handle.join() {
                Ok(_exit_code) => {
                    if is_interactive {
                        println!("[{}] Done", job_id);
                    }
                }
                Err(_) => {
                    if is_interactive {
                        println!("[{}] Failed", job_id);
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) fn poll_jobs(&mut self) -> Result<()> {
        let mut completed_jobs = Vec::new();

        for (job_id, job) in &self.background_jobs {
            if job.handle.is_finished() {
                completed_jobs.push(*job_id);
            }
        }

        for job_id in completed_jobs {
            if let Some(job) = self.background_jobs.remove(&job_id) {
                match job.handle.join() {
                    Ok(_exit_code) => {
                        if self.is_interactive() {
                            println!("[{}] Done", job_id);
                        }
                    }
                    Err(_) => {
                        if self.is_interactive() {
                            println!("[{}] Failed", job_id);
                        }
                    }
                }
            }
        }

        Ok(())
    }

    fn is_interactive(&self) -> bool {
        true
    }

    fn execute_and_or_list(&mut self, and_or: AndOrList) -> Result<i32> {
        let mut result = self.execute_pipeline(and_or.first)?;

        for next in and_or.additional {
            match next {
                brush_parser::ast::AndOr::And(p) if result == 0 => {
                    result = self.execute_pipeline(p)?
                }
                brush_parser::ast::AndOr::Or(p) if result != 0 => {
                    result = self.execute_pipeline(p)?
                }
                _ => {}
            }
        }
        Ok(result)
    }

    fn execute_pipeline(&mut self, pipeline: brush_parser::ast::Pipeline) -> Result<i32> {
        let mut children: Vec<Child> = Vec::new();
        let mut prev_stdout: Option<Stdio> = None;
        let mut last_builtin_status: Option<i32> = None;

        let pipeline_len = pipeline.seq.len();

        for (i, command_node) in pipeline.seq.into_iter().enumerate() {
            let is_last = i == pipeline_len - 1;

            let stdin = prev_stdout.take().unwrap_or_else(Stdio::inherit);
            let stdout = if is_last {
                Stdio::inherit()
            } else {
                Stdio::piped()
            };

            let simple = match command_node {
                Command::Simple(s) => s,
                _ => unimplemented!("Only simple commands supported in pipes"),
            };

            match self.spawn_command(simple, stdin, stdout)? {
                SpawnedProcess::External(mut child) => {
                    if !is_last {
                        if let Some(out) = child.stdout.take() {
                            prev_stdout = Some(Stdio::from(out));
                        }
                    }
                    children.push(child);
                    last_builtin_status = None;
                }
                SpawnedProcess::Builtin(code) => {
                    last_builtin_status = Some(code);
                    prev_stdout = None;
                }
            }
        }

        let mut final_code = 0;
        for mut child in children {
            final_code = child.wait()?.code().unwrap_or(0);
        }

        Ok(last_builtin_status.unwrap_or(final_code))
    }

    fn spawn_command(
        &mut self,
        command: SimpleCommand,
        stdin: Stdio,
        stdout: Stdio,
    ) -> Result<SpawnedProcess> {
        let words = resolve_words(command);
        let cmd_name = words.first().map(|word| word.flatten()).unwrap_or_default();
        let args: Vec<String> = words.iter().skip(1).map(|word| word.flatten()).collect();

        let code = self.run_builtin(&cmd_name, &args)?;
        if code != 127 {
            return Ok(SpawnedProcess::Builtin(code));
        }

        let child = ProcessCommand::new(&cmd_name)
            .args(args)
            .stdin(stdin)
            .stdout(stdout)
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|_| ExecutionError::NotFound(cmd_name))?;

        Ok(SpawnedProcess::External(child))
    }

    fn run_builtin(&mut self, cmd_name: &str, args: &[String]) -> Result<i32> {
        let src = cmd_name.to_string() + " " + &args.join(" ");

        match self.builtins.get(cmd_name) {
            Some(f) => Ok(f(self, args, src)?),
            None => Ok(127),
        }
    }
}

fn resolve_words(mut simple: SimpleCommand) -> Vec<Word> {
    let mut words = Vec::new();
    if let Some(prefix) = simple.prefix.take() {
        for item in prefix.0 {
            if let CommandPrefixOrSuffixItem::Word(w) = item {
                words.push(w);
            }
        }
    }
    if let Some(name) = simple.word_or_name {
        words.push(name);
    }
    if let Some(suffix) = simple.suffix {
        for item in suffix.0 {
            if let CommandPrefixOrSuffixItem::Word(w) = item {
                words.push(w);
            }
        }
    }
    words
}

impl Drop for Executor {
    fn drop(&mut self) {
        let _ = self.wait_for_jobs();
    }
}

/// Error enum for errors encountered during execution.
#[derive(Error, Diagnostic, Debug)]
pub enum ExecutionError {
    /// Errors encounteres due to i/o errors.
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),

    /// Errors encountered while executing builtin functions.
    #[error(transparent)]
    #[diagnostic(transparent)]
    Builtin(#[from] BuiltinFnError),

    /// Error implying that the command was not found.
    #[error("command not found: {0}")]
    #[diagnostic(code(shell::execution::cmd_not_found))]
    NotFound(String),
}
