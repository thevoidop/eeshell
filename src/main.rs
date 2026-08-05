use rustyline::completion::Completer;
use rustyline::highlight::{CmdKind, Highlighter};
use rustyline::hint::Hinter;
use rustyline::history::DefaultHistory;
use rustyline::validate::{ValidationContext, ValidationResult, Validator};
use rustyline::{Config, Context, Editor, Helper, error::ReadlineError};
use std::borrow::Cow;
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

// ---------------------------------------------------------------------
// Syntax Highlighting & Line Editor Setup
// ---------------------------------------------------------------------

#[derive(Default)]
struct ShellHelper;

impl Helper for ShellHelper {}

impl Completer for ShellHelper {
    type Candidate = String;
    fn complete(
        &self,
        _line: &str,
        _pos: usize,
        _ctx: &Context<'_>,
    ) -> rustyline::Result<(usize, Vec<Self::Candidate>)> {
        Ok((0, Vec::new()))
    }
}

impl Hinter for ShellHelper {
    type Hint = String;
    fn hint(&self, _line: &str, _pos: usize, _ctx: &Context<'_>) -> Option<Self::Hint> {
        None
    }
}

impl Validator for ShellHelper {
    fn validate(&self, _ctx: &mut ValidationContext) -> rustyline::Result<ValidationResult> {
        Ok(ValidationResult::Valid(None))
    }
}

impl Highlighter for ShellHelper {
    fn highlight<'l>(&self, line: &'l str, _pos: usize) -> Cow<'l, str> {
        let mut out = String::with_capacity(line.len() * 2);
        let mut is_first_word = true;
        let mut in_word = false;
        let mut in_quote: Option<char> = None; // Track if we are inside a string

        for c in line.chars() {
            // 1. Handle quote toggling
            if c == '"' || c == '\'' {
                if let Some(q) = in_quote {
                    if q == c {
                        // Closing quote found, turn off quote state
                        in_quote = None;
                        out.push(c);
                        continue;
                    }
                } else {
                    // Opening quote found
                    in_quote = Some(c);
                    if !in_word {
                        out.push_str("\x1b[1;33m"); // Bold Yellow for strings
                        in_word = true;
                        is_first_word = false; // The next word after this won't be a command
                    }
                    out.push(c);
                    continue;
                }
            }

            // 2. If we are currently inside a quote, just push the character.
            if in_quote.is_some() {
                out.push(c);
                continue;
            }

            // 3. Handle whitespace outside of quotes
            if c.is_whitespace() {
                out.push(c);
                in_word = false; // Word is over
                continue;
            }

            // 4. Handle Pipes outside of quotes
            if c == '|' {
                out.push_str("\x1b[0m"); // Reset color for the pipe symbol
                out.push(c);
                is_first_word = true; // The very next word will be a new command
                in_word = false;
                continue;
            }

            // 5. Handle normal unquoted characters
            if !in_word {
                if is_first_word {
                    out.push_str("\x1b[1;35m"); // Bold Magenta for command
                    is_first_word = false;
                } else if c == '-' {
                    out.push_str("\x1b[1;36m"); // Bold Cyan for flags
                } else {
                    out.push_str("\x1b[0m"); // Default text color for normal args
                }
                in_word = true;
            }
            out.push(c);
        }

        out.push_str("\x1b[0m"); // Ensure color resets at the end of the line
        Cow::Owned(out)
    }

    fn highlight_prompt<'b, 's: 'b, 'p: 'b>(
        &'s self,
        prompt: &'p str,
        _default: bool,
    ) -> Cow<'b, str> {
        // Strip out rustyline's invisible character markers before printing to prevent macOS Terminal from drifting the cursor.
        if prompt.contains('\x01') || prompt.contains('\x02') {
            Cow::Owned(prompt.replace('\x01', "").replace('\x02', ""))
        } else {
            Cow::Borrowed(prompt)
        }
    }

    fn highlight_char(&self, _line: &str, _pos: usize, _forced: CmdKind) -> bool {
        true
    }
}

// ---------------------------------------------------------------------
// Data types
// ---------------------------------------------------------------------

struct Shell {
    variables: HashMap<String, String>,
    aliases: HashMap<String, String>,
    status_code: i32,
    editor: Editor<ShellHelper, DefaultHistory>,
    vars_path: PathBuf,
    history_path: PathBuf,
}

struct Pipeline {
    commands: Vec<CommandNode>,
}

struct CommandNode {
    program: String,
    args: Vec<String>,
    stdin: Option<String>,
    stdout: Option<Redirect>,
    stderr: Option<Redirect>,
}

#[derive(Debug)]
enum Token {
    Word(String),
    Pipe,
    RedirectOut,
    RedirectIn,
    RedirectAppend,
    RedirectErr,
    RedirectErrAppend,
}

#[derive(Debug)]
enum Redirect {
    Truncate(String),
    Append(String),
}

#[derive(Debug)]
enum LexError {
    UnterminatedQuote,
}

#[derive(Debug)]
enum ParseError {
    ExpectedCommand,
    ExpectedFilename,
    MissingCommandAfterPipe,
}

enum ShellAction {
    Continue,
    Exit,
}

// ---------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------

fn main() {
    let config = Config::default();
    let mut editor = Editor::<ShellHelper, DefaultHistory>::with_config(config)
        .expect("Failed to create line editor");

    editor.set_helper(Some(ShellHelper::default()));

    let home_dir = home::home_dir();

    let history_path = home_dir
        .clone()
        .map(|h| h.join(".eeshell_history"))
        .unwrap_or_else(|| PathBuf::from(".eeshell_history"));

    let vars_path = home_dir
        .clone()
        .map(|h| h.join(".eeshell_vars"))
        .unwrap_or_else(|| PathBuf::from(".eeshell_vars"));

    let rc_path = home_dir
        .map(|h| h.join(".eeshellrc"))
        .unwrap_or_else(|| PathBuf::from(".eeshellrc"));

    // Auto-create .eeshellrc if it doesn't exist
    if !rc_path.exists() {
        let default_rc = r#"# ~/.eeshellrc - eeshell configuration file

# Add your custom aliases here
alias ll="ls -la"
alias c="clear"

# --- PROMPT CONFIGURATION ---
# Note: rustyline automatically handles ANSI colors. Do NOT use \x01 or \x02.

# Option 1: Safe Default
PROMPT="\n\e[100;97;1m eeshell \e[44;97;1m \u \e[46;30;1m \w \e[0m > "

# Option 2: Nerd Font Powerline (Requires a Nerd Font like Meslo, Fira Code, etc.)
# PROMPT="\n\e[44;97;1m  eeshell \e[46;34m\e[46;30;1m  \u \e[100;36m\e[100;97;1m  \w \e[0;90m\e[0m "
"#;
        let _ = std::fs::write(&rc_path, default_rc);
    }

    let _ = editor.load_history(&history_path);
    let variables = Shell::load_variables(&vars_path);

    let mut shell = Shell {
        variables,
        aliases: HashMap::new(),
        status_code: 0,
        editor,
        vars_path,
        history_path,
    };

    shell.run_script(&rc_path);
    shell.run();
}

fn reap_children(children: Vec<Child>) {
    for mut child in children {
        let _ = child.kill();
        let _ = child.wait();
    }
}

impl Shell {
    // -------------------------------------------------------------
    // Lexer
    // -------------------------------------------------------------
    fn lex(&self, input: &str) -> Result<Vec<Token>, LexError> {
        let mut chars = input.chars().peekable();
        let mut tokens = Vec::new();
        let mut current_word: Option<String> = None;

        macro_rules! flush_word {
            () => {
                if let Some(w) = current_word.take() {
                    tokens.push(Token::Word(w));
                }
            };
        }

        while let Some(&c) = chars.peek() {
            if current_word.is_none() && c == '2' {
                let mut lookahead = chars.clone();
                lookahead.next();
                if lookahead.peek() == Some(&'>') {
                    chars.next();
                    chars.next();
                    if chars.peek() == Some(&'>') {
                        chars.next();
                        tokens.push(Token::RedirectErrAppend);
                    } else {
                        tokens.push(Token::RedirectErr);
                    }
                    continue;
                }
            }

            match c {
                ' ' | '\t' | '\n' => {
                    flush_word!();
                    chars.next();
                }

                '|' => {
                    flush_word!();
                    chars.next();
                    tokens.push(Token::Pipe);
                }

                '<' => {
                    flush_word!();
                    chars.next();
                    tokens.push(Token::RedirectIn);
                }

                '>' => {
                    flush_word!();
                    chars.next();

                    if chars.peek() == Some(&'>') {
                        chars.next();
                        tokens.push(Token::RedirectAppend);
                    } else {
                        tokens.push(Token::RedirectOut);
                    }
                }

                '\'' => {
                    chars.next();
                    let buf = current_word.get_or_insert_with(String::new);
                    let mut terminated = false;

                    while let Some(ch) = chars.next() {
                        if ch == '\'' {
                            terminated = true;
                            break;
                        }
                        buf.push(ch);
                    }

                    if !terminated {
                        return Err(LexError::UnterminatedQuote);
                    }
                }

                '"' => {
                    chars.next();
                    let buf = current_word.get_or_insert_with(String::new);
                    let mut terminated = false;

                    while let Some(ch) = chars.next() {
                        match ch {
                            '"' => {
                                terminated = true;
                                break;
                            }
                            '\\' => match chars.peek() {
                                Some(&next) if matches!(next, '"' | '\\' | '$') => {
                                    buf.push(next);
                                    chars.next();
                                }
                                _ => buf.push('\\'),
                            },
                            '$' => {
                                buf.push_str(&self.expand_dollar(&mut chars));
                            }
                            _ => buf.push(ch),
                        }
                    }

                    if !terminated {
                        return Err(LexError::UnterminatedQuote);
                    }
                }

                '\\' => {
                    chars.next();
                    if let Some(next) = chars.next() {
                        let buf = current_word.get_or_insert_with(String::new);
                        buf.push(next);
                    }
                }

                _ => {
                    let starting_new_word = current_word.is_none();
                    let buf = current_word.get_or_insert_with(String::new);

                    if starting_new_word && c == '~' {
                        chars.next();
                        let expand_home = matches!(chars.peek(), None | Some(&'/'));
                        if expand_home {
                            if let Some(home) = home::home_dir() {
                                buf.push_str(&home.to_string_lossy());
                            } else {
                                buf.push('~');
                            }
                        } else {
                            buf.push('~');
                        }
                    }

                    while let Some(&ch) = chars.peek() {
                        if ch.is_whitespace() || matches!(ch, '|' | '<' | '>' | '"' | '\'') {
                            break;
                        }

                        if ch == '\\' {
                            chars.next();
                            if let Some(next) = chars.next() {
                                buf.push(next);
                            }
                            continue;
                        }

                        if ch == '$' {
                            chars.next();
                            buf.push_str(&self.expand_dollar(&mut chars));
                            continue;
                        }

                        buf.push(ch);
                        chars.next();
                    }
                }
            }
        }

        flush_word!();
        Ok(tokens)
    }

    fn expand_dollar(&self, chars: &mut std::iter::Peekable<std::str::Chars>) -> String {
        if chars.peek() == Some(&'?') {
            chars.next();
            return self.status_code.to_string();
        }

        let braced = chars.peek() == Some(&'{');
        if braced {
            chars.next();
        }

        let mut name = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_alphanumeric() || c == '_' {
                name.push(c);
                chars.next();
            } else {
                break;
            }
        }

        if braced && chars.peek() == Some(&'}') {
            chars.next();
        }

        if name.is_empty() {
            return "$".to_string();
        }

        self.variables
            .get(&name)
            .cloned()
            .or_else(|| std::env::var(&name).ok())
            .unwrap_or_default()
    }

    // -------------------------------------------------------------
    // Parser
    // -------------------------------------------------------------

    fn parse(tokens: Vec<Token>) -> Result<Pipeline, ParseError> {
        let mut iter = tokens.into_iter().peekable();
        let mut commands = Vec::new();
        let mut current_program: Option<String> = None;
        let mut current_args: Vec<String> = Vec::new();
        let mut current_stdin: Option<String> = None;
        let mut current_stdout: Option<Redirect> = None;
        let mut current_stderr: Option<Redirect> = None;

        while let Some(token) = iter.next() {
            match token {
                Token::Word(word) => {
                    if current_program.is_none() {
                        current_program = Some(word);
                    } else {
                        current_args.push(word);
                    }
                }
                Token::RedirectOut => match iter.next() {
                    Some(Token::Word(filename)) => {
                        current_stdout = Some(Redirect::Truncate(filename))
                    }
                    _ => return Err(ParseError::ExpectedFilename),
                },
                Token::RedirectAppend => match iter.next() {
                    Some(Token::Word(filename)) => {
                        current_stdout = Some(Redirect::Append(filename))
                    }
                    _ => return Err(ParseError::ExpectedFilename),
                },
                Token::RedirectErr => match iter.next() {
                    Some(Token::Word(filename)) => {
                        current_stderr = Some(Redirect::Truncate(filename))
                    }
                    _ => return Err(ParseError::ExpectedFilename),
                },
                Token::RedirectErrAppend => match iter.next() {
                    Some(Token::Word(filename)) => {
                        current_stderr = Some(Redirect::Append(filename))
                    }
                    _ => return Err(ParseError::ExpectedFilename),
                },
                Token::RedirectIn => match iter.next() {
                    Some(Token::Word(filename)) => current_stdin = Some(filename),
                    _ => return Err(ParseError::ExpectedFilename),
                },
                Token::Pipe => {
                    let program = current_program.take().ok_or(ParseError::ExpectedCommand)?;
                    commands.push(CommandNode {
                        program,
                        args: std::mem::take(&mut current_args),
                        stdin: current_stdin.take(),
                        stdout: current_stdout.take(),
                        stderr: current_stderr.take(),
                    });
                    match iter.peek() {
                        Some(Token::Word(_)) => {}
                        _ => return Err(ParseError::MissingCommandAfterPipe),
                    }
                }
            }
        }

        let program = current_program.take().ok_or(ParseError::ExpectedCommand)?;
        commands.push(CommandNode {
            program,
            args: current_args,
            stdin: current_stdin,
            stdout: current_stdout,
            stderr: current_stderr,
        });

        Ok(Pipeline { commands })
    }

    // -------------------------------------------------------------
    // Scripts & Prompt
    // -------------------------------------------------------------

    fn run_script(&mut self, path: &PathBuf) {
        if let Ok(content) = std::fs::read_to_string(path) {
            for line in content.lines() {
                let input = line.trim();
                if input.is_empty() || input.starts_with('#') {
                    continue;
                }

                if let Some((name, value)) = self.maybe_variable_assignment(input) {
                    self.variables.insert(name, value);
                    continue;
                }

                if let Ok(tokens) = self.lex(input) {
                    if let Ok(pipeline) = Self::parse(tokens) {
                        self.execute(pipeline);
                    }
                }
            }
        }
    }

    fn build_prompt(&self) -> String {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("?"));
        let user = std::env::var("USER").unwrap_or_else(|_| "user".to_string());

        let display_path = match home::home_dir() {
            Some(home) => match cwd.strip_prefix(&home) {
                Ok(stripped) if stripped.as_os_str().is_empty() => "~".to_string(),
                Ok(stripped) => format!("~/{}", stripped.display()),
                Err(_) => cwd.display().to_string(),
            },
            None => cwd.display().to_string(),
        };

        let default_prompt = "\\e[1;34m eeshell \\e[0m @ \\e[1;36m\\u\\e[0m \\e[1;32m\\w\\e[0m > ";

        let prompt_template = self
            .variables
            .get("PROMPT")
            .cloned()
            .unwrap_or_else(|| default_prompt.to_string());

        // Rustyline handles ANSI escape sequences automatically.
        // Strip out \x01 and \x02 so they don't leak raw control bytes to macOS Terminal.
        prompt_template
            .replace("\\x01", "")
            .replace("\\x02", "")
            .replace("\x01", "")
            .replace("\x02", "")
            .replace("\\e", "\x1b")
            .replace("\\033", "\x1b")
            .replace("\\u", &user)
            .replace("\\w", &display_path)
    }

    // -------------------------------------------------------------
    // REPL
    // -------------------------------------------------------------

    fn run(&mut self) {
        loop {
            let full_prompt = self.build_prompt();

            // Handle leading/embedded newlines safely for terminal raw mode.
            // Print everything before the last newline with explicit \r\n (Carriage Return + Line Feed).
            let prompt = if full_prompt.contains('\n') || full_prompt.contains("\\n") {
                let sanitized = full_prompt.replace("\\n", "\n");
                if let Some(idx) = sanitized.rfind('\n') {
                    let (prefix, line) = sanitized.split_at(idx + 1);
                    // Print prefix lines with carriage return (\r) to force cursor to column 0
                    print!("{}\r", prefix.replace('\n', "\r\n"));
                    let _ = std::io::Write::flush(&mut std::io::stdout());
                    line.to_string()
                } else {
                    sanitized
                }
            } else {
                full_prompt
            };

            let readline = self.editor.readline(&prompt);

            match readline {
                Ok(line) => {
                    let input = line.trim().to_string();

                    if !input.is_empty() {
                        let _ = self.editor.add_history_entry(&line);
                    }

                    if input.is_empty() {
                        continue;
                    }

                    if let Some((name, value)) = self.maybe_variable_assignment(&input) {
                        self.variables.insert(name, value);
                        self.status_code = 0;
                        self.save_variables();
                        continue;
                    }

                    let tokens = match self.lex(&input) {
                        Ok(tokens) => tokens,
                        Err(error) => {
                            eprintln!("Lexer error: {:?}", error);
                            self.status_code = 1;
                            continue;
                        }
                    };

                    let pipeline = match Self::parse(tokens) {
                        Ok(pipeline) => pipeline,
                        Err(error) => {
                            eprintln!("Parser error: {:?}", error);
                            self.status_code = 1;
                            continue;
                        }
                    };

                    match self.execute(pipeline) {
                        ShellAction::Continue => {}
                        ShellAction::Exit => break,
                    }
                }

                Err(ReadlineError::Interrupted) => {
                    println!("^C");
                    continue;
                }

                Err(ReadlineError::Eof) => {
                    println!("exit");
                    break;
                }

                Err(err) => {
                    eprintln!("Readline error: {}", err);
                    break;
                }
            }
        }

        let _ = self.editor.save_history(&self.history_path);
        self.save_variables();
    }

    // -------------------------------------------------------------
    // Variables
    // -------------------------------------------------------------

    fn maybe_variable_assignment(&self, input: &str) -> Option<(String, String)> {
        let chars: Vec<char> = input.chars().collect();
        if chars.is_empty() {
            return None;
        }

        let mut i = 0;
        if !(chars[0].is_alphabetic() || chars[0] == '_') {
            return None;
        }
        i += 1;

        while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
            i += 1;
        }
        if i >= chars.len() || chars[i] != '=' {
            return None;
        }

        let name: String = chars[..i].iter().collect();
        let value_raw: String = chars[i + 1..].iter().collect();

        match self.lex(&value_raw) {
            Ok(tokens) if tokens.is_empty() => Some((name, String::new())),
            Ok(tokens) if tokens.len() == 1 => match &tokens[0] {
                Token::Word(word) => Some((name, word.clone())),
                _ => None,
            },
            _ => None,
        }
    }

    fn load_variables(path: &PathBuf) -> HashMap<String, String> {
        let mut map = HashMap::new();
        if let Ok(content) = std::fs::read_to_string(path) {
            for line in content.lines() {
                if let Some(idx) = line.find('=') {
                    let name = line[..idx].to_string();
                    let value = Self::decode_value(&line[idx + 1..]);
                    map.insert(name, value);
                }
            }
        }
        map
    }

    fn save_variables(&self) {
        let mut keys: Vec<&String> = self.variables.keys().collect();
        keys.sort();
        let mut content = String::new();
        for key in keys {
            content.push_str(key);
            content.push('=');
            content.push_str(&Self::encode_value(&self.variables[key]));
            content.push('\n');
        }
        let _ = std::fs::write(&self.vars_path, content);
    }

    fn encode_value(value: &str) -> String {
        value.replace('\\', "\\\\").replace('\n', "\\n")
    }

    fn decode_value(value: &str) -> String {
        let mut out = String::new();
        let mut chars = value.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('\\') => out.push('\\'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        out
    }

    // -------------------------------------------------------------
    // Execution
    // -------------------------------------------------------------

    fn execute(&mut self, pipeline: Pipeline) -> ShellAction {
        if pipeline.commands.is_empty() {
            return ShellAction::Continue;
        }

        if pipeline.commands.len() == 1 {
            let command = &pipeline.commands[0];
            match command.program.as_str() {
                "exit" => return ShellAction::Exit,
                "cd" => {
                    self.handle_cd(&command.args);
                    return ShellAction::Continue;
                }
                "status" => {
                    println!("{}", self.status_code);
                    return ShellAction::Continue;
                }
                "set" => {
                    let mut keys: Vec<&String> = self.variables.keys().collect();
                    keys.sort();
                    for key in keys {
                        println!("{}={}", key, self.variables[key]);
                    }
                    self.status_code = 0;
                    return ShellAction::Continue;
                }
                "unset" => {
                    for name in &command.args {
                        self.variables.remove(name);
                    }
                    self.save_variables();
                    self.status_code = 0;
                    return ShellAction::Continue;
                }
                "alias" => {
                    if let Some(arg) = command.args.first() {
                        if let Some((name, value)) = arg.split_once('=') {
                            let clean_value = value.trim_matches('"').trim_matches('\'');
                            self.aliases
                                .insert(name.to_string(), clean_value.to_string());
                        }
                    } else {
                        for (k, v) in &self.aliases {
                            println!("alias {}='{}'", k, v);
                        }
                    }
                    return ShellAction::Continue;
                }
                _ => {}
            }
        }

        self.execute_pipeline(&pipeline);
        ShellAction::Continue
    }

    fn execute_pipeline(&mut self, pipeline: &Pipeline) {
        let mut previous_stdout = None;
        let mut children: Vec<Child> = Vec::new();

        for (index, command_node) in pipeline.commands.iter().enumerate() {
            let is_last = index == pipeline.commands.len() - 1;

            let mut program_name = command_node.program.clone();
            let mut extra_args = Vec::new();

            if let Some(alias_value) = self.aliases.get(&program_name) {
                let mut parts = alias_value.split_whitespace();
                if let Some(first) = parts.next() {
                    program_name = first.to_string();
                    extra_args = parts.map(String::from).collect();
                }
            }

            let mut command = Command::new(&program_name);
            command.args(&extra_args);
            command.args(&command_node.args);
            command.envs(&self.variables);

            if let Some(stdout) = previous_stdout.take() {
                command.stdin(Stdio::from(stdout));
            }
            if !is_last {
                command.stdout(Stdio::piped());
            }

            if let Some(filename) = &command_node.stdin {
                match File::open(filename) {
                    Ok(file) => {
                        command.stdin(Stdio::from(file));
                    }
                    Err(error) => {
                        eprintln!("{}: {}", filename, error);
                        reap_children(children);
                        self.status_code = 1;
                        return;
                    }
                }
            }

            if let Some(redirect) = &command_node.stdout {
                let file = match redirect {
                    Redirect::Truncate(filename) => OpenOptions::new()
                        .write(true)
                        .create(true)
                        .truncate(true)
                        .open(filename),
                    Redirect::Append(filename) => OpenOptions::new()
                        .write(true)
                        .create(true)
                        .append(true)
                        .open(filename),
                };
                match file {
                    Ok(file) => {
                        command.stdout(Stdio::from(file));
                    }
                    Err(error) => {
                        eprintln!("redirect error: {}", error);
                        reap_children(children);
                        self.status_code = 1;
                        return;
                    }
                }
            }

            if let Some(redirect) = &command_node.stderr {
                let file = match redirect {
                    Redirect::Truncate(filename) => OpenOptions::new()
                        .write(true)
                        .create(true)
                        .truncate(true)
                        .open(filename),
                    Redirect::Append(filename) => OpenOptions::new()
                        .write(true)
                        .create(true)
                        .append(true)
                        .open(filename),
                };
                match file {
                    Ok(file) => {
                        command.stderr(Stdio::from(file));
                    }
                    Err(error) => {
                        eprintln!("redirect error: {}", error);
                        reap_children(children);
                        self.status_code = 1;
                        return;
                    }
                }
            }

            match command.spawn() {
                Ok(mut child) => {
                    if !is_last {
                        previous_stdout = child.stdout.take();
                    }
                    children.push(child);
                }
                Err(error) => {
                    eprintln!("{}: {}", program_name, error);
                    reap_children(children);
                    self.status_code = 127;
                    return;
                }
            }
        }

        if let Some(mut last_child) = children.pop() {
            match last_child.wait() {
                Ok(status) => {
                    self.status_code = status.code().unwrap_or(-1);
                }
                Err(error) => {
                    self.status_code = 1;
                    eprintln!("wait error: {}", error);
                }
            }
        }

        for mut child in children {
            let _ = child.wait();
        }
    }

    fn handle_cd(&mut self, args: &[String]) {
        let home_dir = home::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let target: PathBuf = match args.first() {
            None => home_dir.clone(),
            Some(path) if path == "~" => home_dir.clone(),
            Some(path) if path.starts_with("~/") => home_dir.join(&path[2..]),
            Some(path) => path.into(),
        };

        match std::env::set_current_dir(&target) {
            Ok(_) => {
                self.status_code = 0;
            }
            Err(error) => {
                self.status_code = 1;
                eprintln!("cd: {}", error);
            }
        }
    }
}
