use crate::{
    interpreter::{interpreter::Interpreter, runtime_error::RuntimeError},
    parser::tokens::Token,
};

#[derive(Clone)]
pub struct TraceEntry {
    pub function: String,
    pub token: Token,
}

pub fn fail(message: &str) -> ! {
    eprintln!("\x1b[1;31merror\x1b[0m: {message}");
    std::process::exit(70);
}

const FIRST_CALLS: usize = 8;
const LAST_CALLS: usize = 4;

#[derive(Clone, Default)]
pub struct Trace {
    calls: Vec<TraceEntry>,
    hidden: usize,
}

impl Trace {
    pub fn is_empty(&self) -> bool {
        self.calls.is_empty()
    }

    pub fn push(&mut self, call: TraceEntry) {
        if self.calls.len() == FIRST_CALLS + LAST_CALLS {
            self.calls.remove(FIRST_CALLS);
            self.hidden += 1;
        }
        self.calls.push(call);
    }

    fn show(&self) {
        eprintln!("stack trace, latest call first:");
        for (i, call) in self.calls.iter().enumerate() {
            if i == FIRST_CALLS && self.hidden > 0 {
                let calls = if self.hidden == 1 { "call" } else { "calls" };
                eprintln!("  ... {} more {calls} ...", self.hidden);
            }
            eprintln!("  {} at {}", call.function, call.token.location());
        }
    }
}

pub fn report(message: &str, token: &Token) {
    eprintln!("\x1b[1;31merror\x1b[0m: {message}");
    show_source(token);
    eprintln!();
}

pub fn report_uncaught(interpreter: &mut Interpreter, error: &RuntimeError) {
    let message = interpreter.stringify(&error.value);
    eprintln!("\x1b[1;31merror\x1b[0m: {message}");
    show_source(&error.token);
    if error.trace.calls.len() > 1 {
        error.trace.show();
    }
    eprintln!();
}

fn show_source(token: &Token) {
    let line_number = token.position.line as usize;
    let Some(line) = line_number
        .checked_sub(1)
        .and_then(|index| token.source.text.lines().nth(index))
    else {
        return;
    };

    let column = token.position.column as usize;
    let padding: String = line
        .chars()
        .take(column)
        .map(|c| if c == '\t' { '\t' } else { ' ' })
        .collect();
    let rest = line.chars().count().saturating_sub(column);
    let carets = "^".repeat(token.lexeme.chars().count().min(rest).max(1));

    eprintln!("  --> {}", token.location());
    eprintln!("     |");
    eprintln!("{line_number:4} | {line}");
    eprintln!("     | {padding}\x1b[1;31m{carets}\x1b[0m");
    eprintln!("     |");
}
