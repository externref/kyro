// MIT License

// Copyright (c) 2026 sarthak

// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:

// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.

// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

use crate::{
    interpreter::{interpreter::Interpreter, resolver::Resolver, runtime_error::RuntimeError},
    parser::{parser::Parser, scanner::Scanner},
};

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
        let boot_code = r#"
            class Exception {
                var message: String;

                fn __init__(self, message: String = "") {
                    self.message = message;
                }
                fn __str__(self) {
                    return self.__class__.__name__ + ": " + self.message;
                }
                fn to_string(self) {
                    return self.__str__();
                }
            }
            class ValueError < Exception {}
            class AttributeError < Exception {}
            class TypeError < Exception {}
            class IndexError < Exception {}

            class List {}
            class Dict {}
            class Number {}
            class String {}
            class Bool {}
            class Nil {}
            class Callable {}
            class Class {}
        "#;

        let prev_lines = std::mem::take(&mut self.source_lines);

        let scanner = Scanner::new(boot_code.to_string(), 1);
        let (tokens, _) = scanner.scan_tokens();
        let mut parser = Parser::new(tokens, self.interpreter.next_id);
        let statements = parser.parse();
        self.interpreter.next_id = parser.get_next_id_counter();

        let mut resolver = Resolver::new(&mut self.interpreter);
        resolver.resolve(&statements);

        for stmt in &statements {
            let _ = self.interpreter.execute(stmt);
        }

        self.source_lines = prev_lines;
    }

    pub fn run_file(&mut self, path: &str) -> std::io::Result<()> {
        let file_content = std::fs::read_to_string(path)?;
        self.run(&file_content);
        if self.had_error {
            std::process::exit(70);
        }
        Ok(())
    }

    pub fn run_prompt(&mut self) -> std::io::Result<()> {
        println!("kyro interactive prompt. press ctrl+d to exit.");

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
