pub mod ffi;
pub mod fs;
pub mod io;
pub mod os;
pub mod time;
pub mod util;

use crate::{
    interpreter::{
        callable::KyroCallable, class::KyroClass, environment::Environment, instance::KyroInstance,
        interpreter::Interpreter, resolver::Resolver, runtime_error::RuntimeError, value::Value,
    },
    parser::{parser::Parser, scanner::Scanner},
};
use std::{cell::RefCell, collections::HashMap, path::Path, rc::Rc};

fn resolve_module_path(filename: &str) -> Option<String> {
    let path = Path::new(filename);

    // 1. Standard local file or directory import
    if !filename.starts_with("lib:") {
        if path.is_file() {
            return Some(filename.to_string());
        }
        if path.is_dir() {
            let main_kyro = path.join("main.kyro");
            if main_kyro.is_file() {
                return Some(main_kyro.to_string_lossy().into_owned());
            }
            let main_ky = path.join("main.ky");
            if main_ky.is_file() {
                return Some(main_ky.to_string_lossy().into_owned());
            }
        }
        let file_kyro = format!("{filename}.kyro");
        if Path::new(&file_kyro).is_file() {
            return Some(file_kyro);
        }
        let file_ky = format!("{filename}.ky");
        if Path::new(&file_ky).is_file() {
            return Some(file_ky);
        }
        return None;
    }

    // 2. Library import ("lib:pkg")
    let lib_name = &filename[4..];
    let kyro_home = std::env::var("KYRO_HOME").unwrap_or_else(|_| ".".to_string());
    let home_path = Path::new(&kyro_home);

    let candidates = vec![
        // User-declared lib modules & folders
        home_path.join("lib").join(format!("{lib_name}.kyro")),
        home_path.join("lib").join(format!("{lib_name}.ky")),
        home_path.join("lib").join(lib_name).join("main.kyro"),
        home_path.join("lib").join(lib_name).join("main.ky"),
        // Downloaded packages directory
        home_path
            .join("lib")
            .join("packages")
            .join(lib_name)
            .join("main.kyro"),
        home_path
            .join("lib")
            .join("packages")
            .join(lib_name)
            .join("main.ky"),
        home_path
            .join("lib")
            .join("packages")
            .join(format!("{lib_name}.kyro")),
        home_path
            .join("lib")
            .join("packages")
            .join(format!("{lib_name}.ky")),
    ];

    for candidate in candidates {
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().into_owned());
        }
    }

    None
}

pub struct Use;

impl KyroCallable for Use {
    fn arity(&self) -> usize {
        1
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments.into_iter().next().unwrap();
        let filename = match first_arg {
            Value::String(s) => s,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Argument to use() must be a string.",
                    interpreter.current_token.clone(),
                ));
            }
        };

        if let Some(cached_module) = interpreter.modules.get(&filename) {
            return Ok(cached_module.clone());
        }

        let module_instance = if filename == "os" || filename == "std:os" {
            os::get_module()
        } else if filename == "io" || filename == "std:io" {
            io::get_module()
        } else if filename == "time" || filename == "std:time" {
            time::get_module()
        } else if filename == "fs" || filename == "std:fs" {
            fs::get_module()
        } else if filename == "util" || filename == "std:util" {
            util::get_module()
        } else if filename == "ffi" || filename == "std:ffi" {
            ffi::get_module()
        } else {
            let resolved_filename = match resolve_module_path(&filename) {
                Some(p) => p,
                None => {
                    return Err(interpreter.raise_error(
                        "ValueError",
                        &format!("Failed to resolve module '{filename}'. File or folder 'main.kyro' not found."),
                        interpreter.current_token.clone(),
                    ));
                }
            };

            let file_content = match std::fs::read_to_string(&resolved_filename) {
                Ok(content) => content,
                Err(e) => {
                    return Err(interpreter.raise_error(
                        "ValueError",
                        &format!("Failed to load module file '{resolved_filename}': {e}"),
                        interpreter.current_token.clone(),
                    ));
                }
            };

            let scanner = Scanner::new(file_content.clone(), 1);
            let (tokens, scanner_errors) = scanner.scan_tokens();
            if !scanner_errors.is_empty() {
                for (line, msg, lex) in scanner_errors {
                    report_module_error(&file_content, &resolved_filename, line, &lex, &msg);
                }
                return Err(interpreter.raise_error(
                    "TypeError",
                    &format!(
                        "Lexical syntax errors found inside imported module '{resolved_filename}'."
                    ),
                    interpreter.current_token.clone(),
                ));
            }

            let mut parser = Parser::new(tokens, interpreter.next_id);
            let statements = parser.parse();
            interpreter.next_id = parser.get_next_id_counter();

            if !parser.errors.is_empty() {
                for (token, message) in parser.errors {
                    report_module_error(
                        &file_content,
                        &resolved_filename,
                        token.line,
                        &token.lexeme,
                        &message,
                    );
                }
                return Err(interpreter.raise_error(
                    "TypeError",
                    &format!("Parsing errors found inside imported module '{resolved_filename}'."),
                    interpreter.current_token.clone(),
                ));
            }

            let module_env = Rc::new(RefCell::new(Environment::from_enclosing(
                interpreter.environment.clone(),
            )));

            module_env
                .borrow_mut()
                .define("__name__".to_string(), Value::String(filename.clone()));

            let previous_env = std::mem::replace(&mut interpreter.environment, module_env.clone());

            let mut resolver = Resolver::new(interpreter);
            let resolve_success = resolver.resolve(&statements);

            if !resolve_success {
                for (token, message) in resolver.errors {
                    report_module_error(
                        &file_content,
                        &resolved_filename,
                        token.line,
                        &token.lexeme,
                        &message,
                    );
                }
                interpreter.environment = previous_env;
                return Err(interpreter.raise_error(
                    "TypeError",
                    &format!("Static analysis resolution failed inside imported module '{resolved_filename}'."),
                    interpreter.current_token.clone(),
                ));
            }

            for stmt in statements {
                if let Err(e) = interpreter.execute(&stmt) {
                    interpreter.environment = previous_env;
                    match e {
                        RuntimeError::Error { token, value } => {
                            report_module_error(
                                &file_content,
                                &resolved_filename,
                                token.line,
                                &token.lexeme,
                                &value.to_string(),
                            );
                            return Err(interpreter.raise_error(
                                "TypeError",
                                &format!(
                                    "Runtime error inside imported module '{resolved_filename}'."
                                ),
                                interpreter.current_token.clone(),
                            ));
                        }
                        _ => return Err(e),
                    }
                }
            }

            let module_values = module_env.borrow().get_values();

            interpreter.environment = previous_env;

            let class = Rc::new(KyroClass {
                name: filename.to_string(),
                superclasses: Vec::new(),
                methods: HashMap::new(),
                class_variables: RefCell::new(HashMap::new()),
                doc: None,
            });

            Value::Instance(Rc::new(RefCell::new(KyroInstance {
                class,
                fields: module_values,
            })))
        };

        interpreter
            .modules
            .insert(filename.clone(), module_instance.clone());
        Ok(module_instance)
    }

    fn name(&self) -> &str {
        "use"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["module".to_string()]
    }
}

fn report_module_error(source: &str, filename: &str, line: usize, lexeme: &str, msg: &str) {
    let lines: Vec<String> = source.lines().map(|s| s.to_string()).collect();
    eprintln!("\x1b[1;31merror\x1b[0m: {msg}");

    if line > 0 && line <= lines.len() {
        let line_content = &lines[line - 1];
        eprintln!("  --> {filename}:{line}:");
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
}

pub struct DirFn;

impl KyroCallable for DirFn {
    fn arity(&self) -> usize {
        1
    }

    fn call(
        &self,
        _interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments.into_iter().next().unwrap();
        let mut names: Vec<String> = Vec::new();

        match &first_arg {
            Value::Instance(instance) => {
                let inst = instance.borrow();
                for key in inst.fields.keys() {
                    names.push(key.clone());
                }
                let mut stack = vec![inst.class.clone()];
                while let Some(cls) = stack.pop() {
                    for key in cls.methods.keys() {
                        names.push(key.clone());
                    }
                    for supercls in &cls.superclasses {
                        stack.push(supercls.clone());
                    }
                }
            }
            Value::Class(class) => {
                let mut stack = vec![class.clone()];
                while let Some(cls) = stack.pop() {
                    for key in cls.methods.keys() {
                        names.push(key.clone());
                    }
                    for supercls in &cls.superclasses {
                        stack.push(supercls.clone());
                    }
                }
                names.push("__name__".to_string());
            }
            Value::Callable(_) => {
                names.push("__name__".to_string());
            }
            Value::List(_) => {
                for method in &[
                    "clear", "contains", "filter", "index_of", "insert", "join", "len", "map",
                    "pop", "push", "remove", "reverse", "slice", "sort",
                ] {
                    names.push(method.to_string());
                }
            }
            Value::Dict(_) => {
                for method in &[
                    "clear", "entries", "get", "has_key", "keys", "len", "merge", "remove",
                    "values",
                ] {
                    names.push(method.to_string());
                }
            }
            Value::String(_) => {
                for method in &[
                    "contains",
                    "ends_with",
                    "index_of",
                    "len",
                    "repeat",
                    "replace",
                    "slice",
                    "split",
                    "starts_with",
                    "to_lower",
                    "to_number",
                    "to_upper",
                    "trim",
                ] {
                    names.push(method.to_string());
                }
            }
            Value::Number(_) => {
                for method in &[
                    "abs",
                    "ceil",
                    "clamp",
                    "floor",
                    "pow",
                    "round",
                    "round_to",
                    "sqrt",
                    "to_binary",
                    "to_hex",
                ] {
                    names.push(method.to_string());
                }
            }
            _ => {}
        }

        names.sort();
        names.dedup();

        let deduped_vals: Vec<Value> = names.into_iter().map(Value::String).collect();
        Ok(Value::List(Rc::new(RefCell::new(deduped_vals))))
    }

    fn name(&self) -> &str {
        "dir"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["item".to_string()]
    }
}

pub struct IdFn;

impl KyroCallable for IdFn {
    fn arity(&self) -> usize {
        1
    }

    fn call(
        &self,
        _interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments.into_iter().next().unwrap();
        let address = match &first_arg {
            Value::Instance(instance) => Rc::as_ptr(instance) as usize,
            Value::List(list) => Rc::as_ptr(list) as usize,
            Value::Dict(dict) => Rc::as_ptr(dict) as usize,
            Value::Class(class) => Rc::as_ptr(class) as usize,
            Value::Callable(callable) => Rc::as_ptr(callable) as *const () as usize,
            Value::String(s) => s.as_ptr() as usize,
            val => val as *const Value as usize,
        };
        Ok(Value::Number(address as f64))
    }

    fn name(&self) -> &str {
        "id"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["item".to_string()]
    }
}

pub struct IsInstanceFn;

impl KyroCallable for IsInstanceFn {
    fn arity(&self) -> usize {
        2
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut args_iter = arguments.into_iter();
        let first_arg = args_iter.next().unwrap();
        let second_arg = args_iter.next().unwrap();

        let target_class = match &second_arg {
            Value::Class(cls) => cls,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Second argument to is_instance() must be a class.",
                    interpreter.current_token.clone(),
                ));
            }
        };

        if target_class.name == "Object" {
            return Ok(Value::Bool(true));
        }

        match &first_arg {
            Value::Instance(inst) => {
                let mut stack = vec![inst.borrow().class.clone()];
                while let Some(cls) = stack.pop() {
                    if Rc::ptr_eq(&cls, target_class) || cls.name == target_class.name {
                        return Ok(Value::Bool(true));
                    }
                    for supercls in &cls.superclasses {
                        stack.push(supercls.clone());
                    }
                }
                Ok(Value::Bool(false))
            }
            Value::String(_) => Ok(Value::Bool(target_class.name == "String")),
            Value::Number(_) => Ok(Value::Bool(target_class.name == "Number")),
            Value::Bool(_) => Ok(Value::Bool(target_class.name == "Bool")),
            Value::Nil => Ok(Value::Bool(target_class.name == "Nil")),
            Value::List(_) => Ok(Value::Bool(target_class.name == "List")),
            Value::Dict(_) => Ok(Value::Bool(target_class.name == "Dict")),
            Value::Callable(_) => Ok(Value::Bool(target_class.name == "Callable")),
            Value::Class(_) => Ok(Value::Bool(target_class.name == "Class")),
            Value::Slice { .. } => Ok(Value::Bool(false)),
        }
    }

    fn name(&self) -> &str {
        "is_instance"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["item".to_string(), "class".to_string()]
    }
}

pub struct TypeOfFn;

impl KyroCallable for TypeOfFn {
    fn arity(&self) -> usize {
        1
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments.into_iter().next().unwrap();
        let class_name = match &first_arg {
            Value::Nil => "Nil",
            Value::Bool(_) => "Bool",
            Value::Number(_) => "Number",
            Value::String(_) => "String",
            Value::List(_) => "List",
            Value::Dict(_) => "Dict",
            Value::Class(_) => "Class",
            Value::Instance(inst) => return Ok(Value::Class(inst.borrow().class.clone())),
            Value::Callable(_) => "Callable",
            Value::Slice { .. } => "Object",
        };

        let global_cls = interpreter
            .environment
            .borrow()
            .get(class_name)
            .unwrap_or(Value::Nil);

        Ok(global_cls)
    }

    fn name(&self) -> &str {
        "type_of"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["value".to_string()]
    }
}

pub struct RangeFn;

impl KyroCallable for RangeFn {
    fn arity(&self) -> usize {
        2
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut args_iter = arguments.into_iter();
        let first_arg = args_iter.next().unwrap();
        let second_arg = args_iter.next().unwrap();

        let start = match first_arg {
            Value::Number(n) => n,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "First argument 'start' must be a number.",
                    interpreter.current_token.clone(),
                ));
            }
        };

        let end = match second_arg {
            Value::Number(n) => n,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Second argument 'end' must be a number.",
                    interpreter.current_token.clone(),
                ));
            }
        };

        let step = if let Some(third_arg) = args_iter.next() {
            match third_arg {
                Value::Number(n) => n,
                _ => {
                    return Err(interpreter.raise_error(
                        "TypeError",
                        "Third argument 'step' must be a number.",
                        interpreter.current_token.clone(),
                    ));
                }
            }
        } else {
            1.0
        };

        if step == 0.0 {
            return Err(interpreter.raise_error(
                "ValueError",
                "Range step size cannot be zero.",
                interpreter.current_token.clone(),
            ));
        }

        let mut values = Vec::new();
        if step > 0.0 {
            let mut curr = start;
            while curr < end {
                values.push(Value::Number(curr));
                curr += step;
            }
        } else {
            let mut curr = start;
            while curr > end {
                values.push(Value::Number(curr));
                curr += step;
            }
        }

        Ok(Value::List(Rc::new(RefCell::new(values))))
    }

    fn name(&self) -> &str {
        "range"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["start".to_string(), "end".to_string(), "step".to_string()]
    }

    fn default_value(
        &self,
        _interpreter: &mut Interpreter,
        param_name: &str,
    ) -> Option<Result<Value, RuntimeError>> {
        if param_name == "step" {
            Some(Ok(Value::Number(1.0)))
        } else {
            None
        }
    }
}
