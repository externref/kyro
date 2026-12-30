use crate::{
    bundle::Bundle,
    diagnostics::{fail, report, report_uncaught},
    interpreter::{chunk::Proto, compiler::Compiler, interpreter::Interpreter},
    parser::{parser::Parser, scanner::Scanner, stmt::Stmt},
    project::{FILE_NAME, Project},
};
use std::rc::Rc;

// bootstrap code for required classes from native classes interface
pub const BOOTSTRAP_SRC: &str = include_str!("bootstrap.kyro");

pub struct Kyro {
    had_error: bool,
    interpreter: Interpreter,
}

impl Default for Kyro {
    fn default() -> Self {
        let mut kyro = Kyro {
            had_error: false,
            interpreter: Interpreter::new(),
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
        let scanner = Scanner::new("bootstrap.kyro", BOOTSTRAP_SRC); // scanner for reading tokens from file
        let (tokens, _) = scanner.scan_tokens(); // tokens extracted from the file using scanner
        let mut parser = Parser::new(tokens); // creates ASTs derived from syntax grammar
        let statements = parser.parse();

        assert!(parser.errors.is_empty(), "bootstrap.kyro failed to parse");
        let script = Compiler::compile(&statements).expect("bootstrap.kyro failed to compile");
        let globals = self.interpreter.globals();
        if let Err(error) = self.interpreter.run_script(script, globals) {
            panic!("bootstrap.kyro failed to run: {}", error.value);
        }
    }

    pub fn interpreter(&mut self) -> &mut Interpreter {
        &mut self.interpreter
    }

    pub fn run_file(&mut self, path: &str) -> std::io::Result<()> {
        // read and run a kyro file, any valid path works irrespective to the extension.
        let file_content = std::fs::read_to_string(path)?;
        match Project::of_script(path) {
            Ok(Some(project)) => {
                if let Err(message) = project.enter() {
                    fail(&message);
                }
                self.interpreter.libraries = project.libraries;
            }
            Ok(None) => {}
            Err(message) => fail(&message),
        }
        self.run_program(path, &file_content);
        Ok(())
    }

    pub fn run_project(&mut self) -> std::io::Result<()> {
        let script = match Project::here() {
            Ok(Some(project)) => project.enter().and_then(|()| project.script()),
            Ok(None) => Err(format!(
                "there is no {FILE_NAME} in this folder or above it. create one with 'kyro init'."
            )),
            Err(message) => Err(message),
        };
        let script = script.unwrap_or_else(|message| fail(&message));
        self.interpreter.project_script = Some(script.clone());
        self.run_file(&script)
    }

    pub fn run_bundle(&mut self, bundle: Bundle) {
        let (name, text) = bundle.main();
        self.interpreter.libraries = bundle.libraries.clone();
        self.interpreter.bundle = bundle;
        self.run_program(&name, &text);
    }

    fn run_program(&mut self, name: &str, src: &str) {
        self.run(name, src);
        if self.had_error {
            std::process::exit(70);
        }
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

                    self.run("<repl>", trimmed);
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

    pub fn parse(name: &str, src: &str) -> Option<Vec<Stmt>> {
        let scanner = Scanner::new(name, src);
        let (tokens, scanner_errors) = scanner.scan_tokens();
        if !scanner_errors.is_empty() {
            for (token, message) in scanner_errors {
                report(&message, &token);
            }
            return None;
        }

        let mut parser = Parser::new(tokens);
        let statements = parser.parse();
        // reports error if any found.
        if !parser.errors.is_empty() {
            for (token, message) in parser.errors {
                report(&message, &token);
            }
            return None;
        }
        Some(statements)
    }

    pub fn compile(name: &str, src: &str) -> Option<Rc<Proto>> {
        let statements = Self::parse(name, src)?;
        match Compiler::compile(&statements) {
            Ok(script) => Some(script),
            Err(errors) => {
                for (token, message) in errors {
                    report(&message, &token);
                }
                None
            }
        }
    }

    pub fn run(&mut self, name: &str, src: &str) -> bool {
        // same as above, refer to bootstrap function
        self.had_error = true;

        let Some(script) = Self::compile(name, src) else {
            return false;
        };

        let globals = self.interpreter.globals();
        match self.interpreter.run_script(script, globals) {
            Ok(()) => self.had_error = self.interpreter.finish_tasks(),
            Err(error) => {
                report_uncaught(&mut self.interpreter, &error);
            }
        }
        !self.had_error
    }
}

#[cfg(test)]
mod tests {
    use super::Kyro;
    use crate::interpreter::{
        callable::KyroCallable, gc, interpreter::Interpreter, runtime_error::RuntimeError,
        value::Value,
    };
    use std::rc::Rc;

    struct References;
    impl KyroCallable for References {
        fn arity(&self) -> usize {
            1
        }
        fn call(&self, _i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
            let Some(Value::List(list)) = a.first() else {
                panic!("not a list");
            };
            Ok(Value::Number(Rc::strong_count(list) as f64))
        }
        fn name(&self) -> &str {
            "references"
        }
    }

    fn assert_frees(code: &str) {
        for source in [
            format!("{code} var after = references(list);"),
            format!("var after; fn f() {{ {code} after = references(list); }} f();"),
            format!(
                "var after; async fn f() {{ {code} after = references(list); }} var t = f(); await t;"
            ),
        ] {
            let mut kyro = Kyro::new();
            let globals = kyro.interpreter.globals();
            globals
                .borrow_mut()
                .define("references".into(), Value::Callable(Rc::new(References)));
            let setup = "var list = [1]; var before = references(list);";
            kyro.run("test", &format!("{setup} {source}"));
            assert!(!kyro.had_error, "{source}");

            let count = |name| globals.borrow().get(name).unwrap().to_string();
            assert_eq!(count("after"), count("before"), "{source}");
        }
    }

    #[test]
    fn circles_are_collected() {
        let node = "class N { fn __init__(self) { self.keep = list; } fn go(self) {} }";
        for work in [
            "fn work() { var l = [list]; l.push(l); }",
            "fn work() { var l = [list]; l.push(l); l.push(l); }",
            "fn work() { var d = {\"k\": list}; d[\"d\"] = [d]; }",
            "fn work() { var a = N(); var b = N(); a.other = b; b.other = a; }",
            "fn work() { var a = N(); a.callback = a.go; }",
            "fn work() { var a = N(); a.callback = fn() { return a; }; }",
            "fn work() { var a = N(); a.items = []; a.items.push(a); a.add = a.items.push; }",
            "fn work() { fn again(n = list) { return again; } var keep = list; fn b() { return [b, keep]; } }",
            "fn work() { class C { var v = list; fn me(self) { return C; } } }",
            "fn work() { var l = [1].map(fn(x) { return list; }); l.push(l); }",
            "fn work() { var a = N(); a.next = N(); var tail = a.next; tail.next = N(); tail.next.next = a; }",
            "async fn work() { var a = N(); a.task = later(a); await a.task; } async fn later(a) { return a; }",
        ] {
            let mut kyro = Kyro::new();
            let globals = kyro.interpreter.globals();
            let source = format!("var list = [1]; {node} {work} work();");
            kyro.run("test", &source);
            assert!(!kyro.had_error, "{source}");

            let count = || match globals.borrow().get("list") {
                Some(Value::List(list)) => Rc::strong_count(&list) - 1,
                _ => panic!("no list"),
            };
            gc::collect();
            assert_eq!(count(), 1, "{source}");
        }
    }

    #[test]
    fn values_in_use_are_not_collected() {
        let mut kyro = Kyro::new();
        let source = r#"
class N { fn __init__(self, v) { self.v = v; self.me = self; } fn get(self) { return self.v; } }
var kept = N("global");
fn make() { var n = N("closure"); var self_ref = fn() { return [n.get(), self_ref]; }; return self_ref; }
var closure = make();
var bound = N("bound").get;
var push = (fn() { var l = [1]; l.push(l); return l.push; })();
fn main() {
    var local = N("local");
    for (var i in [1, 2, 3]) {
        var inner = N("inner");
        var waste = 0;
        while (waste < 9000) { N(waste); waste += 1; }
        if (inner.me.get() != "inner" or local.me.me.get() != "local") throw "lost a local";
    }
    return [local.get(), N("temporary"), closure()[0], bound(), kept.me.get()];
}
var result = main();
push(5);
if (result[0] != "local" or result[1].me.get() != "temporary" or result[2] != "closure") throw "lost a value";
if (result[3] != "bound" or result[4] != "global" or closure()[1]()[0] != "closure") throw "lost a value";
"#;
        kyro.run("test", source);
        assert!(!kyro.had_error);
        gc::collect();
        kyro.run(
            "test",
            "if (closure()[0] != \"closure\" or kept.me.v != \"global\") throw \"lost\";",
        );
        assert!(!kyro.had_error);
    }

    #[test]
    fn variables_are_freed_when_their_scope_ends() {
        for code in [
            "{ var a = list; }",
            "{ var a = list; { var b = a; } }",
            "{ var a = list; var f = fn() { return a; }; f(); }",
            "if (true) { var a = list; }",
            "for (var i = 0; i < 2; i += 1) { var a = list; }",
            "for (var i in [1, 2]) { var a = list; }",
            "for (var a in [list, list]) {}",
            "for (var i in [1, 2]) { var a = list; if (i == 1) continue; }",
            "for (var i in [1, 2]) { var a = list; break; }",
            "for (var i in [1, 2]) { { var a = list; { var b = a; break; } } }",
            "var n = 0; while (n < 2) { var a = list; n += 1; if (n == 1) continue; }",
            "for (var i in [1, 2]) { try { var a = list; continue; } catch (e) {} }",
            "try { var a = list; } catch (e) {}",
            "try { var a = list; throw 1; } catch (e) {}",
            "try { for (var a in [list]) { throw a; } } catch (e) {}",
            "try { var a = list; var f = fn() { return a; }; throw 1; } catch (e) {}",
            "var sizes = [a.len() for var a in [list, list]];",
            "{ class A { fn go(self) { return list; } } A().go(); }",
            "(fn(a) { var b = a; })(list);",
        ] {
            assert_frees(code);
        }
    }
}
