use crate::{
    interpreter::{interpreter::Interpreter, resolver::Resolver, runtime_error::RuntimeError},
    parser::{parser::Parser, scanner::Scanner},
};

// bootstrap code for required classes from native classes interface
const BOOTSTRAP_SRC: &str = include_str!("bootstrap.kyro");

pub struct Kyro {
    had_error: bool,
    interpreter: Interpreter,
    source_lines: Vec<String>,
}

impl Default for Kyro {
    fn default() -> Self {
        let mut kyro = Kyro {
            had_error: false,
            interpreter: Interpreter::new(),
            source_lines: Vec::new(),
        };
        kyro.bootstrap();
        kyro
    }
}

impl Kyro {
    pub fn new() -> Kyro {
        Self::default()
    }

    fn bootstrap(&mut self) {
        let prev_lines = std::mem::take(&mut self.source_lines);

        let scanner = Scanner::new(BOOTSTRAP_SRC.to_string(), 1); // scanner for reading tokens from file
        let (tokens, _) = scanner.scan_tokens(); // tokens extracted from the file using scanner
        let mut parser = Parser::new(tokens, self.interpreter.next_id); // creates ASTs derived from syntax grammar
        let statements = parser.parse(); // creates ASTs derived from syntax grammar
        self.interpreter.next_id = parser.get_next_id_counter();

        let mut resolver = Resolver::new(&mut self.interpreter); // required for handling environments, controls scope of variabels and declarations
        resolver.resolve(&statements);

        for stmt in &statements {
            let _ = self.interpreter.execute(stmt); // runs each statement and expression in the interpreter with binded environments
        }

        self.source_lines = prev_lines;
    }

    pub fn run_file(&mut self, path: &str) -> std::io::Result<()> {
        // read and run a kyro file, any valid path works irrespective to the extension.
        let file_content = std::fs::read_to_string(path)?;
        self.run(&file_content);
        if self.had_error {
            std::process::exit(70);
        }
        Ok(())
    }

    pub fn run_prompt(&mut self) -> std::io::Result<()> {
        println!("kyro interactive prompt. press ctrl+d to exit.");
        // TODO: use own CLI instead of rustyline
        let mut rl = rustyline::DefaultEditor::new()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;

        loop {
            let readline = rl.readline("> ");
            match readline {
                Ok(line) => {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    let _ = rl.add_history_entry(trimmed);

                    self.run(trimmed);
                }
                Err(rustyline::error::ReadlineError::Interrupted) => {
                    println!("KeyboardInterrupt");
                    break;
                }
                Err(rustyline::error::ReadlineError::Eof) => {
                    println!("Exit");
                    break;
                }
                Err(err) => {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::Other,
                        format!("REPL terminal read failure: {err}"),
                    ));
                }
            }
        }
        Ok(())
    }

    fn run(&mut self, src: &str) {
        // same as above, refer to bootstrap function
        self.source_lines = src.lines().map(|s| s.to_string()).collect();
        self.had_error = false;

        let scanner = Scanner::new(src.to_string(), 1);
        let (tokens, scanner_errors) = scanner.scan_tokens();
        if !scanner_errors.is_empty() {
            for (line, msg, lex) in scanner_errors {
                self.report_context_error(line, &lex, &msg);
            }
            return;
        }

        let mut parser = Parser::new(tokens, self.interpreter.next_id);
        let statements = parser.parse();
        self.interpreter.next_id = parser.get_next_id_counter();
        // reports error if any found.
        if !parser.errors.is_empty() {
            for (token, message) in parser.errors {
                self.report_context_error(token.line, &token.lexeme, &message);
            }
            return;
        }

        let mut resolver = Resolver::new(&mut self.interpreter);
        resolver.resolve(&statements);

        if !resolver.errors.is_empty() {
            for (token, message) in resolver.errors {
                self.report_context_error(token.line, &token.lexeme, &message);
            }
            return;
        }

        for stmt in statements {
            if let Err(error) = self.interpreter.execute(&stmt) {
                match error {
                    RuntimeError::Error { token, value } => {
                        let error_message = self.interpreter.stringify(&value);
                        self.report_context_error(token.line, &token.lexeme, &error_message);
                    }
                    RuntimeError::Return(_) => {}
                    RuntimeError::Break | RuntimeError::Continue => {}
                }
                break;
            }
        }
    }

    fn report_context_error(&mut self, line: usize, lexeme: &str, msg: &str) {
        // used for reporting formatted errors to the console.
        eprintln!("\x1b[1;31merror\x1b[0m: {msg}");

        if line > 0 && line <= self.source_lines.len() {
            let line_content = &self.source_lines[line - 1];
            eprintln!("  --> line {line}:");
            eprintln!("     |");
            eprintln!("{:4} | {line_content}", line);

            let col = if lexeme.is_empty() {
                line_content.len()
            } else {
                line_content.find(lexeme).unwrap_or(0)
            };

            let padding = " ".repeat(col);
            let carets = "^".repeat(lexeme.len().max(1));

            eprintln!("     | {}\x1b[1;31m{}\x1b[0m", padding, carets);
            eprintln!("     |");
        }
        eprintln!();
        self.had_error = true;
    }
}
