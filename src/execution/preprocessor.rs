use super::{ExecutionError, Executor};
use brush_parser::word::{self, Parameter, ParameterExpr, SpecialParameter, WordPiece};
use brush_parser::{ParseError, WordParseError};
use brush_parser::{
    Parser, ParserOptions, SourceInfo,
    ast::{
        AndOr, AndOrList, AssignmentValue, Command, CommandPrefixOrSuffixItem, CompoundCommand,
        CompoundList, Pipeline, Program, SimpleCommand, UnexpandedArithmeticExpr,
    },
};
use gag::BufferRedirect;
use miette::{Diagnostic, SourceSpan};
use std::collections::{BTreeMap, HashMap};
use std::env;
use std::io::Read;
use thiserror::Error;
use yash_arith::eval;
use yash_arith::{Env as YashEnv, Error as YashError};

pub(crate) fn preprocess(inp: &str) -> Result<Option<Program>, PreprocessError> {
    if inp.trim().is_empty() {
        return Ok(None);
    }

    let options = ParserOptions::default();
    let source_info = SourceInfo {
        source: "main".to_string(),
    };

    let mut parser = Parser::new(inp.as_bytes(), &options, &source_info);
    let ast = parser
        .parse_program()
        .map_err(|e| PreprocessError::ParserError {
            input: inp.to_string(),
            at: match &e {
                brush_parser::ParseError::ParsingNearToken(token) => {
                    let loc = token.location();
                    (
                        loc.start.index as usize,
                        (loc.end.index - loc.start.index) as usize,
                    )
                        .into()
                }
                _ => (0, 0).into(),
            },
            source: e,
        })?;

    let expanded_ast = expand_program(ast, &options)?;

    Ok(Some(expanded_ast))
}

fn expand_program(
    mut program: Program,
    options: &ParserOptions,
) -> Result<Program, PreprocessError> {
    for complete_command in &mut program.complete_commands {
        expand_complete_command(complete_command, options)?;
    }
    Ok(program)
}

fn expand_complete_command(
    complete_command: &mut CompoundList,
    options: &ParserOptions,
) -> Result<(), PreprocessError> {
    for item in &mut complete_command.0 {
        expand_and_or_list(&mut item.0, options)?;
    }
    Ok(())
}

fn expand_and_or_list(
    and_or_list: &mut AndOrList,
    options: &ParserOptions,
) -> Result<(), PreprocessError> {
    expand_pipeline(&mut and_or_list.first, options)?;
    for and_or in &mut and_or_list.additional {
        match and_or {
            AndOr::And(pipeline) | AndOr::Or(pipeline) => {
                expand_pipeline(pipeline, options)?;
            }
        }
    }
    Ok(())
}

fn expand_pipeline(
    pipeline: &mut Pipeline,
    options: &ParserOptions,
) -> Result<(), PreprocessError> {
    for command in &mut pipeline.seq {
        expand_command(command, options)?;
    }
    Ok(())
}

fn expand_command(command: &mut Command, options: &ParserOptions) -> Result<(), PreprocessError> {
    match command {
        Command::Simple(simple_cmd) => {
            expand_simple_command(simple_cmd, options)?;
        }
        Command::Compound(compound_cmd, _redirects) => {
            expand_compound_command(compound_cmd, options)?;
        }
        Command::Function(_) | Command::ExtendedTest(_) => {}
    }
    Ok(())
}

fn expand_simple_command(
    simple_cmd: &mut SimpleCommand,
    options: &ParserOptions,
) -> Result<(), PreprocessError> {
    if let Some(word) = &mut simple_cmd.word_or_name {
        word.value = expand_word_string(&word.value, options)?;
    }

    if let Some(prefix) = &mut simple_cmd.prefix {
        for item in &mut prefix.0 {
            expand_prefix_suffix_item(item, options)?;
        }
    }

    if let Some(suffix) = &mut simple_cmd.suffix {
        for item in &mut suffix.0 {
            expand_prefix_suffix_item(item, options)?;
        }
    }

    Ok(())
}

fn expand_compound_command(
    compound_cmd: &mut CompoundCommand,
    options: &ParserOptions,
) -> Result<(), PreprocessError> {
    match compound_cmd {
        CompoundCommand::BraceGroup(bg) => {
            expand_complete_command(&mut bg.0, options)?;
        }
        CompoundCommand::Subshell(ss) => {
            expand_complete_command(&mut ss.0, options)?;
        }
        CompoundCommand::ForClause(fc) => {
            if let Some(values) = &mut fc.values {
                for word in values {
                    word.value = expand_word_string(&word.value, options)?;
                }
            }
            expand_complete_command(&mut fc.body.0, options)?;
        }
        CompoundCommand::WhileClause(wc) | CompoundCommand::UntilClause(wc) => {
            expand_complete_command(&mut wc.0, options)?;
            expand_complete_command(&mut wc.1.0, options)?;
        }
        CompoundCommand::IfClause(ic) => {
            expand_complete_command(&mut ic.condition, options)?;
            expand_complete_command(&mut ic.then, options)?;
            if let Some(elses) = &mut ic.elses {
                for e in elses {
                    if let Some(cond) = &mut e.condition {
                        expand_complete_command(cond, options)?;
                    }
                    expand_complete_command(&mut e.body, options)?;
                }
            }
        }
        CompoundCommand::CaseClause(cc) => {
            cc.value.value = expand_word_string(&cc.value.value, options)?;
            for item in &mut cc.cases {
                for pattern in &mut item.patterns {
                    pattern.value = expand_word_string(&pattern.value, options)?;
                }
                if let Some(cmd) = &mut item.cmd {
                    expand_complete_command(cmd, options)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn expand_prefix_suffix_item(
    item: &mut CommandPrefixOrSuffixItem,
    options: &ParserOptions,
) -> Result<(), PreprocessError> {
    match item {
        CommandPrefixOrSuffixItem::Word(word) => {
            word.value = expand_word_string(&word.value, options)?;
        }
        CommandPrefixOrSuffixItem::AssignmentWord(assign, word) => {
            match &mut assign.value {
                AssignmentValue::Scalar(wv) => {
                    wv.value = expand_word_string(&wv.value, options)?;
                }
                AssignmentValue::Array(elems) => {
                    for (_, wv) in elems {
                        wv.value = expand_word_string(&wv.value, options)?;
                    }
                }
            }
            word.value = expand_word_string(&word.value, options)?;
        }
        _ => {}
    }
    Ok(())
}

fn expand_word_string(word_str: &str, options: &ParserOptions) -> Result<String, PreprocessError> {
    let parsed_words = word::parse(word_str, options)
        .map_err(|e| PreprocessError::ExpansionError { source: e })?;
    let mut expanded = String::new();

    for w in parsed_words {
        expanded.push_str(&expand_word_piece(&w.piece)?);
    }
    Ok(expanded)
}

fn expand_word_piece(piece: &WordPiece) -> Result<String, PreprocessError> {
    match piece {
        WordPiece::Text(s) | WordPiece::SingleQuotedText(s) => Ok(s.clone()),
        WordPiece::DoubleQuotedSequence(pieces) => {
            let mut res = String::new();
            for wp in pieces {
                res.push_str(&expand_word_piece(&wp.piece)?);
            }
            Ok(res)
        }
        WordPiece::ParameterExpansion(expr) => Ok(expand_parameter(expr)?),
        WordPiece::CommandSubstitution(cmd) | WordPiece::BackquotedCommandSubstitution(cmd) => {
            Ok(expand_command_substitution(cmd)?)
        }
        WordPiece::ArithmeticExpression(expr) => Ok(expand_arithmetic(expr)?),
        WordPiece::TildePrefix(prefix) => Ok(expand_tilde(prefix)?),
        WordPiece::EscapeSequence(s) => Ok(expand_escape_sequence(s)?),
        WordPiece::AnsiCQuotedText(s) => Ok(expand_ansi_c_quoted_text(s)?),
        _ => todo!(),
    }
}

fn expand_parameter(expr: &ParameterExpr) -> Result<String, PreprocessError> {
    if let ParameterExpr::Parameter { parameter, .. } = expr {
        match parameter {
            Parameter::Named(name) => Ok(env::var(name).unwrap_or_default()),
            Parameter::Special(spec) => match spec {
                SpecialParameter::ShellName => Ok(env::args().next().unwrap_or_default()),
                SpecialParameter::ProcessId => Ok(std::process::id().to_string()),
                _ => Ok(String::new()),
            },
            Parameter::Positional(pos) => Ok(env::args().nth(*pos as usize).unwrap_or_default()),
            _ => Ok(String::new()),
        }
    } else {
        Ok(String::new())
    }
}

fn expand_command_substitution(cmd: &str) -> Result<String, PreprocessError> {
    let ast = preprocess(cmd)?;
    let Some(ast) = ast else {
        return Ok(String::new());
    };

    let Some(mut buf) = BufferRedirect::stdout().ok() else {
        return Err(PreprocessError::GenericError(
            "cannot capture stdout".to_string(),
        ));
    };

    let mut sub_executor = Executor::new();
    sub_executor.execute(ast)?;

    let mut result = String::new();
    buf.read_to_string(&mut result)
        .map_err(|_| PreprocessError::GenericError("cannot read captured stdout".to_string()))?;

    Ok(result.trim_end_matches('\n').to_string())
}

fn expand_arithmetic(expr: &UnexpandedArithmeticExpr) -> Result<String, PreprocessError> {
    let input = expr.to_string();
    let mut env = HashMap::new();

    let result = eval(&input, &mut env)?;
    Ok(result.to_string())
}

fn expand_tilde(prefix: &str) -> Result<String, PreprocessError> {
    if prefix.is_empty() {
        if let Ok(home) = env::var("HOME") {
            Ok(home)
        } else if let Some(dir) = dirs::home_dir() {
            Ok(dir.to_string_lossy().to_string())
        } else {
            Ok("~".to_string())
        }
    } else {
        Ok(format!("~{}", prefix))
    }
}

fn expand_escape_sequence(s: &str) -> Result<String, PreprocessError> {
    let expanded = match s {
        "\\n" => "\n",
        "\\t" => "\t",
        "\\r" => "\r",
        "\\\\" => "\\",
        "\\$" => "$",
        "\\`" => "`",
        "\\\"" => "\"",
        _ => s.strip_prefix('\\').unwrap_or(s),
    };
    Ok(expanded.to_string())
}

fn expand_ansi_c_quoted_text(s: &str) -> Result<String, PreprocessError> {
    match unescape::unescape(s) {
        Some(expanded) => Ok(expanded),
        None => Ok(s.to_string()),
    }
}

/// Error enum for errors encountered during preprocessing of input.
#[derive(Error, Diagnostic, Debug)]
pub enum PreprocessError {
    /// Errors encountered due to use of invalid syntax.
    #[error("syntax error: {source}")]
    #[diagnostic(code(shell::preprocess::syntax_error))]
    ParserError {
        #[source_code]
        input: String,
        #[label("here")]
        at: SourceSpan,
        source: ParseError,
    },

    /// Errors encountered during expansion of variables.
    #[error("word expansion error: {source}")]
    #[diagnostic(code(shell::preprocess::expansion_error))]
    ExpansionError { source: WordParseError },

    /// Errors encountered while performing arithmetic.
    #[error("arithmetic error")]
    #[diagnostic(code(shell::preprocess::math_error))]
    ArithmeticError(
        #[from]
        YashError<
            <BTreeMap<String, String> as YashEnv>::GetVariableError,
            <HashMap<String, String> as YashEnv>::AssignVariableError,
        >,
    ),

    /// Errors encountered while executing subcommands.
    #[error(transparent)]
    #[diagnostic(transparent)]
    SubcommandExecutionError(#[from] ExecutionError),

    /// Generic Errors.
    #[error("{0}")]
    #[diagnostic(code(shell::preprocess::generic_error))]
    GenericError(String),
}
