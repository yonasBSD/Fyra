<div align="center">
 
 # Fyra 🦀

[![Crates.io](https://img.shields.io/crates/v/fyra.svg)](https://crates.io/crates/fyra)
[![Docs.rs](https://img.shields.io/docsrs/fyra)](https://docs.rs/fyra)
[![License](https://img.shields.io/crates/l/fyra)]()

</div>
  
> **Note: This project is abandoned and no longer maintained.** I built it with the purpose of learing rust and getting my hands dirty in shell. It will not receive any further updates.

Fyra (Fire + Lyra) is a Unix shell written in Rust. It was designed as a learning project to explore systems programming concepts like process management, pipelines, AST manipulation, and terminal I/O.

## 💫 Features

- [x] REPL
- [x] Simple Pipelines
- [x] Background jobs
- [x] Variable expansion
- [x] Command substitution
- [x] Arithmetic expansion
- [x] Tilde expansion
- [x] Escape sequence expansion
- [x] Prompt customization
- [x] Some Built-in commands
- [x] Rich error diagnostics
- [ ] I/O redirections
- [ ] Compound commands
- [ ] Shell scripting
- [ ] Signal handling
- [ ] Tab completion
- [ ] Glob expansion

## Installation

### Adding to your project (Lib)

```sh
cargo add fyra
```

### Bin

```sh
cargo install fyra
```

## Building from source
Requires Rust 2024 edition (nightly or Rust 1.85+).
  
```sh  
cargo build --release
./target/release/fyra
```

## Builtin Commands

| Command | Usage | Description |  
|---------|-------|-------------|  
| `true` | `true` | Returns exit code `0` |
| `false` | `false` | Returns exit code `1` |
| `exit` | `exit [code]` | Exits the shell with the given code (default `0`) |
| `wait` | `wait` | Waits for all background jobs to complete |
| `cd` | `cd [dir]` | Changes the working directory. `cd -` returns to `$OLDPWD`, no arg goes to `$HOME` |
| `which` | `which <cmd>` | Prints the path of a command |
| `set` | `set <key> = <value>` | Sets an environment variable |
| `unset` | `unset <key>` | Removes an environment variable |

## PS1 variables

PS1 can be changed via:
```sh
set PS1 = "\u@\h \W\$ "
```

| Sequence | Description | Example Output |
|----------|-------------|----------------|
| `\n` | Newline | |
| `\r` | Carriage return | |
| `\a` | Terminal bell (`0x07`) | |
| `\[` | Start non-printing sequence (for ANSI colors) | |
| `\]` | End non-printing sequence | |
| `\u` | Current username | `alice` |
| `\h` | Hostname up to first `.` | `myhost` |  
| `\H` | Full hostname | `myhost.local` |  
| `\w` | Current directory with `~` for `$HOME` | `~/projects` |  
| `\W` | Basename of current directory | `projects` |  
| `\?` | Exit code of last command | `0` |  
| `\$` | `#` if root, `$` otherwise | `$` |
| `\t` | Current time (HH:MM:SS) |`14:30:05` |
| `\d` | Current date (Day Mon DD) | `Tue Mar 25` |
| `\v` | Shell version | `0.1.0-dev` |

## Escape Sequences (for PS1)

| Sequence | Description |
|----------|-------------|
| `\\` | Literal backslash |
| `\e` | ASCII escape character (`0x1b`) |
| `\0nnn` | Octal character value (up to 3 digits) |

## Shell Escape Sequences

| Sequence | Description |
|----------|-------------|
| `\\` | Literal backslash |
| `\n` | Newline |
| `\t` | Tab |
| `\r` | Carriage return |
| `\$` | Literal `$` |
| `` \` `` | Literal backtick |
| `\"` | Literal `"` |
