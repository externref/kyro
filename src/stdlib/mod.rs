#[cfg(feature = "canvas")]
pub mod canvas;
pub mod crypto;
pub mod ffi;
pub mod fs;
pub mod inspect;
pub mod io;
pub mod json;
mod native;
pub mod net;
pub mod os;
pub mod sqlite;
pub mod task;
pub mod time;
pub mod util;

use crate::{
    diagnostics::{report, report_uncaught},
    interpreter::{
        callable::KyroCallable,
        class::KyroClass,
        compiler::Compiler,
        environment::Environment,
        instance::KyroInstance,
        interpreter::Interpreter,
        runtime_error::RuntimeError,
        value::{Map, Value},
    },
    parser::{parser::Parser, scanner::Scanner},
    project::{library_folder, library_hint},
};
use std::{cell::RefCell, collections::HashMap, path::Path, rc::Rc};

type NativeModule = (&'static str, fn() -> Value);

pub const NATIVE_MODULES: &[NativeModule] = &[
    #[cfg(feature = "canvas")]
    ("std:canvas", canvas::get_module),
    ("std:crypto", crypto::get_module),
    ("std:ffi", ffi::get_module),
    ("std:fs", fs::get_module),
    ("std:inspect", inspect::get_module),
    ("std:io", io::get_module),
    ("std:json", json::get_module),
    ("std:net", net::get_module),
    ("std:os", os::get_module),
    ("std:sqlite", sqlite::get_module),
    ("std:task", task::get_module),
    ("std:time", time::get_module),
    ("std:util", util::get_module),
];

pub fn find_native_module(name: &str) -> Option<NativeModule> {
    // "canvas", "crypto", "inspect", "json", "net" and "sqlite" only work with the prefix
    let is_match = |full: &str| {
        name == full
            || full.strip_prefix("std:") == Some(name)
                && !matches!(
                    name,
                    "canvas" | "crypto" | "inspect" | "json" | "net" | "sqlite"
                )
    };
    let found = NATIVE_MODULES.iter().find(|(full, _)| is_match(full));
    found.copied()
}

pub fn resolve_module_path(filename: &str, importer: &str) -> Option<String> {
    // 1. Standard local file or directory import
    if !filename.starts_with("lib:") {
        let relative = filename.strip_prefix("./").unwrap_or(filename);
        let beside = Path::new(importer).with_file_name("").join(relative);
        let beside = beside.to_string_lossy().replace('\\', "/");
        return resolve_local_module(&beside).or_else(|| resolve_local_module(filename));
    }

    // 2. Library import ("lib:pkg")
    let lib_name = &filename[4..];
    let library = library_folder(importer)?;
    let packages = library.join("packages");
    let candidates = [
        // User-declared lib modules & folders
        library.join(format!("{lib_name}.kyro")),
        library.join(format!("{lib_name}.ky")),
        library.join(lib_name).join("main.kyro"),
        library.join(lib_name).join("main.ky"),
        // Downloaded packages directory
        packages.join(lib_name).join("main.kyro"),
        packages.join(lib_name).join("main.ky"),
        packages.join(format!("{lib_name}.kyro")),
        packages.join(format!("{lib_name}.ky")),
    ];

    for candidate in candidates {
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().into_owned());
        }
    }

    None
}

pub fn is_library_file(file: &str) -> bool {
    if file.starts_with("lib:") {
        return true;
    }
    let library = library_folder(file).and_then(|library| std::fs::canonicalize(library).ok());
    library.is_some_and(|library| {
        std::fs::canonicalize(file).is_ok_and(|file| file.starts_with(library))
    })
}

fn resolve_local_module(filename: &str) -> Option<String> {
    let candidates = [
        filename.to_string(),
        format!("{filename}/main.kyro"),
        format!("{filename}/main.ky"),
        format!("{filename}.kyro"),
        format!("{filename}.ky"),
    ];
    candidates
        .into_iter()
        .find(|candidate| Path::new(candidate).is_file())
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
                    interpreter.current_token(),
                ));
            }
        };

        let importer = &interpreter.current_token().source.name;
        if let Some(message) = interpreter.libraries.problem(&filename, importer) {
            let token = interpreter.current_token();
            return Err(interpreter.raise_error("ValueError", &message, token));
        }

        if let Some(cached_module) = interpreter.modules.get(&filename) {
            return Ok(cached_module.clone());
        }

        let mut module_key = filename.clone();
        let module_instance = if let Some((_, get_module)) = find_native_module(&filename) {
            get_module()
        } else {
            let importer = interpreter.current_token().source.name.clone();
            let bundled = interpreter.bundle.find(&filename, &importer);
            let resolved_filename = match bundled
                .clone()
                .or_else(|| resolve_module_path(&filename, &importer))
            {
                Some(p) => p,
                None => {
                    let hint = match library_hint(&filename, &importer) {
                        "" => " File or folder 'main.kyro' not found.",
                        hint => hint,
                    };
                    return Err(interpreter.raise_error(
                        "ValueError",
                        &format!("Failed to resolve module '{filename}'.{hint}"),
                        interpreter.current_token(),
                    ));
                }
            };

            module_key = match &bundled {
                Some(name) => format!("bundle:{name}"),
                None => std::fs::canonicalize(&resolved_filename)
                    .map_or(resolved_filename.clone(), |path| {
                        path.to_string_lossy().into_owned()
                    }),
            };
            if let Some(cached_module) = interpreter.modules.get(&module_key) {
                return Ok(cached_module.clone());
            }
            if interpreter.loading_modules.contains(&module_key) {
                return Err(interpreter.raise_error(
                    "ValueError",
                    &format!("Circular import of module '{filename}'."),
                    interpreter.current_token(),
                ));
            }

            let file_content = match &bundled {
                Some(name) => Ok(interpreter.bundle.text(name)),
                None => std::fs::read_to_string(&resolved_filename),
            };
            let file_content = match file_content {
                Ok(content) => content,
                Err(e) => {
                    return Err(interpreter.raise_error(
                        "IOError",
                        &format!("Failed to load module file '{resolved_filename}': {e}"),
                        interpreter.current_token(),
                    ));
                }
            };

            let scanner = Scanner::new(&resolved_filename, &file_content);
            let (tokens, scanner_errors) = scanner.scan_tokens();
            if !scanner_errors.is_empty() {
                for (token, message) in scanner_errors {
                    report(&message, &token);
                }
                return Err(interpreter.raise_error(
                    "TypeError",
                    &format!(
                        "Lexical syntax errors found inside imported module '{resolved_filename}'."
                    ),
                    interpreter.current_token(),
                ));
            }

            let mut parser = Parser::new(tokens);
            let statements = parser.parse();

            if !parser.errors.is_empty() {
                for (token, message) in parser.errors {
                    report(&message, &token);
                }
                return Err(interpreter.raise_error(
                    "TypeError",
                    &format!("Parsing errors found inside imported module '{resolved_filename}'."),
                    interpreter.current_token(),
                ));
            }

            let script = match Compiler::compile(&statements) {
                Ok(script) => script,
                Err(errors) => {
                    for (token, message) in errors {
                        report(&message, &token);
                    }
                    return Err(interpreter.raise_error(
                        "TypeError",
                        &format!("Static analysis resolution failed inside imported module '{resolved_filename}'."),
                        interpreter.current_token(),
                    ));
                }
            };

            let module_env = Rc::new(RefCell::new(Environment::from_enclosing(
                interpreter.globals(),
            )));
            module_env
                .borrow_mut()
                .define("__name__".to_string(), Value::String(filename.clone()));

            interpreter.loading_modules.push(module_key.clone());
            let result = interpreter.run_script(script, module_env.clone());
            interpreter.loading_modules.pop();
            if let Err(error) = result {
                report_uncaught(interpreter, &error);
                return Err(interpreter.raise_error(
                    "TypeError",
                    &format!("Runtime error inside imported module '{resolved_filename}'."),
                    interpreter.current_token(),
                ));
            }

            let module_values = module_env.borrow().get_values();

            let class = Rc::new(KyroClass {
                name: filename.to_string(),
                superclasses: Vec::new(),
                methods: HashMap::new(),
                class_variables: RefCell::new(Map::new()),
                doc: None,
            });

            Value::Instance(Rc::new(RefCell::new(KyroInstance {
                class,
                fields: module_values,
            })))
        };

        interpreter
            .modules
            .insert(module_key, module_instance.clone());
        Ok(module_instance)
    }

    fn name(&self) -> &str {
        "use"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["module".to_string()]
    }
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
        let names = member_names(&first_arg);
        Ok(Value::list(names.into_iter().map(Value::String).collect()))
    }

    fn name(&self) -> &str {
        "dir"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["item".to_string()]
    }
}

pub fn member_names(value: &Value) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();

    match value {
        Value::Instance(instance) => {
            let inst = instance.borrow();
            for key in inst.fields.keys() {
                names.push(key.clone());
            }
            let mut stack = vec![inst.class.clone()];
            while let Some(cls) = stack.pop() {
                for key in cls
                    .methods
                    .keys()
                    .chain(cls.class_variables.borrow().keys())
                {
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
                for key in cls
                    .methods
                    .keys()
                    .chain(cls.class_variables.borrow().keys())
                {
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
                "clear", "contains", "filter", "index_of", "insert", "join", "len", "map", "pop",
                "push", "remove", "reverse", "slice", "sort",
            ] {
                names.push(method.to_string());
            }
        }
        Value::Dict(_) => {
            for method in &[
                "clear", "entries", "get", "has_key", "keys", "len", "merge", "remove", "values",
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
        Value::Task(_) => names.extend(["cancel".to_string(), "is_done".to_string()]),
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
    names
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
            Value::Task(task) => Rc::as_ptr(task) as usize,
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
                    interpreter.current_token(),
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
            Value::Task(_) => Ok(Value::Bool(target_class.name == "Task")),
            Value::Slice(_) | Value::Undefined => Ok(Value::Bool(false)),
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
            Value::Task(_) => "Task",
            Value::Slice(_) | Value::Undefined => "Object",
        };

        let global_cls = interpreter
            .globals()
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
                    interpreter.current_token(),
                ));
            }
        };

        let end = match second_arg {
            Value::Number(n) => n,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Second argument 'end' must be a number.",
                    interpreter.current_token(),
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
                        interpreter.current_token(),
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
                interpreter.current_token(),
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

        Ok(Value::list(values))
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
