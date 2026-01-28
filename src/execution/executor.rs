use anyhow::{Context, Result};
use brush_parser::ast::{
    AndOrList, Command, CommandPrefixOrSuffixItem, CompoundListItem, Program, SeparatorOperator,
    SimpleCommand, Word,
};
use std::collections::HashMap;
use std::env;
use std::path::PathBuf;
use std::process::{Child, Command as ProcessCommand, Stdio};
use std::thread::{self, JoinHandle};

// Represents a process that has been started but not yet finished.
enum SpawnedProcess {
    External(Child),
    Builtin(i32),
}

// Represents a job running in background.
struct BackgroundJob {
    handle: JoinHandle<i32>,
    command: String,
}

pub(crate) struct Executor {
    last_exit_code: i32,
    background_jobs: HashMap<usize, BackgroundJob>,
    next_job_id: usize,
}

impl Executor {
    pub(crate) fn new() -> Self {
        Self {
            last_exit_code: 0,
            background_jobs: HashMap::new(),
            next_job_id: 0,
        }
    }

    // Entry point for a parsed program.
    pub(crate) fn execute(&mut self, program: Program) -> Result<i32> {
        self.poll_jobs()?;
        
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
                // Basic job handling
                SeparatorOperator::Async => {
                    let job_id = self.spawn_background_job(and_or.clone())?;
                    if self.is_interactive() {  
                        println!("[{}] {}", job_id, and_or);  
                    }
                    
                    result = 0; // Background jobs succeed initially
                }
                SeparatorOperator::Sequence => {
                    result = self.execute_and_or_list(and_or)?;
                }
            }
        }
        Ok(result)
    }
    
    // Spawns a background job via threading.
    // TODO: Refactor and store shell state properly.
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
            command
        };
        
        self.background_jobs.insert(job_id, job);
        Ok(job_id)
    }
    
    // Waits for all background jobs to complete.
    pub fn wait_for_jobs(&mut self) -> Result<()> {  
        let is_interactive = self.is_interactive();
        
        for (job_id, job) in self.background_jobs.drain() {  
            match job.handle.join() {  
                Ok(exit_code) => {  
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
    
    // Checks if any background jobs are completed.
    pub fn poll_jobs(&mut self) -> Result<()> {  
        let mut completed_jobs = Vec::new();  
          
        for (job_id, job) in &self.background_jobs {  
            if job.handle.is_finished() {  
                completed_jobs.push(*job_id);  
            }  
        }  
          
        for job_id in completed_jobs {  
            if let Some(job) = self.background_jobs.remove(&job_id) {  
                match job.handle.join() {  
                    Ok(exit_code) => {  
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
        // TODO: Check if shell is interactive instead of always returning true.
        true  
    }  

    // Handles && and || logic.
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

    // Handles both single commands and multi stage pipes.
    fn execute_pipeline(&mut self, pipeline: brush_parser::ast::Pipeline) -> Result<i32> {
        let mut children: Vec<Child> = Vec::new();
        let mut prev_stdout: Option<Stdio> = None;
        let mut last_builtin_status: Option<i32> = None;

        let pipeline_len = pipeline.seq.len();

        for (i, command_node) in pipeline.seq.into_iter().enumerate() {
            let is_last = i == pipeline_len - 1;

            // Setup I/O: Use the pipe from the previous command or the shell's stdin.
            let stdin = prev_stdout.take().unwrap_or_else(Stdio::inherit);
            let stdout = if is_last {
                Stdio::inherit()
            } else {
                Stdio::piped()
            };

            // Resolve to a SimpleCommand
            let simple = match command_node {
                Command::Simple(s) => s,
                _ => unimplemented!("Only simple commands supported in pipes"),
            };

            // Dispatch: Builtin vs External
            match self.spawn_command(simple, stdin, stdout)? {
                SpawnedProcess::External(mut child) => {
                    if !is_last {
                        // Capture stdout handle for the next command in the pipe.
                        if let Some(out) = child.stdout.take() {
                            prev_stdout = Some(Stdio::from(out));
                        }
                    }
                    children.push(child);
                    last_builtin_status = None;
                }
                SpawnedProcess::Builtin(code) => {
                    last_builtin_status = Some(code);
                    prev_stdout = None; // Simplification: builtins break the pipe.
                }
            }
        }

        // Wait for all processes to finish to avoid zombies.
        let mut final_code = 0;
        for mut child in children {
            final_code = child.wait()?.code().unwrap_or(0);
        }

        // If the last thing executed was a builtin, use its code.
        Ok(last_builtin_status.unwrap_or(final_code))
    }

    // Decides if a command is a builtin or needs to be spawned as a process.
    fn spawn_command(
        &mut self,
        command: SimpleCommand,
        stdin: Stdio,
        stdout: Stdio,
    ) -> Result<SpawnedProcess> {
        let words = resolve_words(command);
        let cmd_name = words.first().map(|word| word.flatten()).unwrap_or_default();
        let args: Vec<String> = words.iter().skip(1).map(|word| word.flatten()).collect();

        // Try builtins first.
        let code = self.run_builtin(&cmd_name, &args)?;
        if code != 127 {
            return Ok(SpawnedProcess::Builtin(code));
        }

        // Spawn external process.
        let child = ProcessCommand::new(&cmd_name)
            .args(args)
            .stdin(stdin)
            .stdout(stdout)
            .stderr(Stdio::inherit())
            .spawn()
            .context(format!("Failed to spawn {}", cmd_name))?;

        Ok(SpawnedProcess::External(child))
    }

    fn run_builtin(&mut self, cmd_name: &str, args: &[String]) -> Result<i32> {
        match cmd_name {
            "cd" => {
                let path = args
                    .first()
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."));
                env::set_current_dir(path)?;
                Ok(0)
            }
            "exit" => {
                let code = args.first().and_then(|s| s.parse().ok()).unwrap_or(0);
                Ok(code + 1000)
            }
            "wait" => {
                self.wait_for_jobs()?;
                Ok(0)
            }
            "true" => Ok(0),
            "false" => Ok(1),
            _ => Ok(127), // 127 signals not found
        }
    }
}

// Helper to extract words from the AST into a flat list.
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
