use crate::interpreter::{
    callable::KyroCallable, class::KyroClass, instance::KyroInstance, interpreter::Interpreter,
    runtime_error::RuntimeError, value::Value,
};
use std::{
    cell::RefCell, collections::HashMap, fs::OpenOptions, io::Write, path::Path, rc::Rc,
    time::UNIX_EPOCH,
};

pub fn get_module() -> Value {
    let class = Rc::new(KyroClass {
        name: "fs".to_string(),
        superclasses: Vec::new(),
        methods: HashMap::new(),
        class_variables: RefCell::new(HashMap::new()),
        doc: Some("Native filesystem and path operations module.".to_string()),
    });

    let mut fields = HashMap::new();

    fields.insert("__name__".to_string(), Value::String("std:fs".to_string()));
    fields.insert("read_file".to_string(), Value::Callable(Rc::new(ReadFile)));
    fields.insert(
        "write_file".to_string(),
        Value::Callable(Rc::new(WriteFile)),
    );
    fields.insert(
        "append_file".to_string(),
        Value::Callable(Rc::new(AppendFile)),
    );
    fields.insert(
        "read_bytes".to_string(),
        Value::Callable(Rc::new(ReadBytes)),
    );
    fields.insert(
        "write_bytes".to_string(),
        Value::Callable(Rc::new(WriteBytes)),
    );
    fields.insert("exists".to_string(), Value::Callable(Rc::new(Exists)));
    fields.insert("is_file".to_string(), Value::Callable(Rc::new(IsFile)));
    fields.insert("is_dir".to_string(), Value::Callable(Rc::new(IsDir)));
    fields.insert(
        "is_absolute".to_string(),
        Value::Callable(Rc::new(IsAbsolute)),
    );
    fields.insert(
        "remove_file".to_string(),
        Value::Callable(Rc::new(RemoveFile)),
    );
    fields.insert("copy".to_string(), Value::Callable(Rc::new(CopyFile)));
    fields.insert("rename".to_string(), Value::Callable(Rc::new(RenameFile)));
    fields.insert(
        "create_dir".to_string(),
        Value::Callable(Rc::new(CreateDir)),
    );
    fields.insert(
        "remove_dir".to_string(),
        Value::Callable(Rc::new(RemoveDir)),
    );
    fields.insert("read_dir".to_string(), Value::Callable(Rc::new(ReadDir)));
    fields.insert("file_size".to_string(), Value::Callable(Rc::new(FileSize)));
    fields.insert(
        "canonicalize".to_string(),
        Value::Callable(Rc::new(Canonicalize)),
    );
    fields.insert(
        "parent_dir".to_string(),
        Value::Callable(Rc::new(ParentDir)),
    );
    fields.insert("filename".to_string(), Value::Callable(Rc::new(Filename)));
    fields.insert("extension".to_string(), Value::Callable(Rc::new(Extension)));
    fields.insert("temp_dir".to_string(), Value::Callable(Rc::new(TempDir)));
    fields.insert("temp_file".to_string(), Value::Callable(Rc::new(TempFile)));
    fields.insert(
        "modified_time".to_string(),
        Value::Callable(Rc::new(ModifiedTime)),
    );
    fields.insert("metadata".to_string(), Value::Callable(Rc::new(MetadataFn)));

    let instance = KyroInstance { class, fields };
    Value::Instance(Rc::new(RefCell::new(instance)))
}

pub struct ReadFile;
impl KyroCallable for ReadFile {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let path = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to read_file() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        match std::fs::read_to_string(&path) {
            Ok(content) => Ok(Value::String(content)),
            Err(e) => Err(i.raise_error(
                "ValueError",
                &format!("Failed to read file '{path}': {e}"),
                i.current_token.clone(),
            )),
        }
    }
    fn name(&self) -> &str {
        "read_file"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct WriteFile;
impl KyroCallable for WriteFile {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut iter = a.into_iter();
        let path = match iter.next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "First argument to write_file() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        let content = iter.next().map_or("".to_string(), |v| v.to_string());
        match std::fs::write(&path, content) {
            Ok(_) => Ok(Value::Nil),
            Err(e) => Err(i.raise_error(
                "ValueError",
                &format!("Failed to write file '{path}': {e}"),
                i.current_token.clone(),
            )),
        }
    }
    fn name(&self) -> &str {
        "write_file"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string(), "content".to_string()]
    }
    fn default_value(&self, _i: &mut Interpreter, p: &str) -> Option<Result<Value, RuntimeError>> {
        if p == "content" {
            Some(Ok(Value::String("".to_string())))
        } else {
            None
        }
    }
}

pub struct AppendFile;
impl KyroCallable for AppendFile {
    fn arity(&self) -> usize {
        2
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut iter = a.into_iter();
        let path = match iter.next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "First argument to append_file() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        let content = iter.next().unwrap().to_string();

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .map_err(|e| {
                i.raise_error(
                    "ValueError",
                    &format!("Failed to open file '{path}' for appending: {e}"),
                    i.current_token.clone(),
                )
            })?;

        file.write_all(content.as_bytes()).map_err(|e| {
            i.raise_error(
                "ValueError",
                &format!("Failed to append to file '{path}': {e}"),
                i.current_token.clone(),
            )
        })?;

        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "append_file"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string(), "content".to_string()]
    }
}

pub struct ReadBytes;
impl KyroCallable for ReadBytes {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let path = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to read_bytes() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        match std::fs::read(&path) {
            Ok(bytes) => {
                let list: Vec<Value> = bytes.into_iter().map(|b| Value::Number(b as f64)).collect();
                Ok(Value::List(Rc::new(RefCell::new(list))))
            }
            Err(e) => Err(i.raise_error(
                "ValueError",
                &format!("Failed to read bytes from '{path}': {e}"),
                i.current_token.clone(),
            )),
        }
    }
    fn name(&self) -> &str {
        "read_bytes"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct WriteBytes;
impl KyroCallable for WriteBytes {
    fn arity(&self) -> usize {
        2
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut iter = a.into_iter();
        let path = match iter.next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "First argument to write_bytes() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        let bytes_list = match iter.next().unwrap() {
            Value::List(l) => l,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Second argument to write_bytes() must be a list of numbers.",
                    i.current_token.clone(),
                ));
            }
        };

        let raw_bytes: Vec<u8> = bytes_list
            .borrow()
            .iter()
            .map(|v| match v {
                Value::Number(n) => *n as u8,
                _ => 0,
            })
            .collect();

        match std::fs::write(&path, raw_bytes) {
            Ok(_) => Ok(Value::Nil),
            Err(e) => Err(i.raise_error(
                "ValueError",
                &format!("Failed to write bytes to '{path}': {e}"),
                i.current_token.clone(),
            )),
        }
    }
    fn name(&self) -> &str {
        "write_bytes"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string(), "bytes_list".to_string()]
    }
}

pub struct Exists;
impl KyroCallable for Exists {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let path = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to exists() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        Ok(Value::Bool(Path::new(&path).exists()))
    }
    fn name(&self) -> &str {
        "exists"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct IsFile;
impl KyroCallable for IsFile {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let path = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to is_file() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        Ok(Value::Bool(Path::new(&path).is_file()))
    }
    fn name(&self) -> &str {
        "is_file"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct IsDir;
impl KyroCallable for IsDir {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let path = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to is_dir() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        Ok(Value::Bool(Path::new(&path).is_dir()))
    }
    fn name(&self) -> &str {
        "is_dir"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct IsAbsolute;
impl KyroCallable for IsAbsolute {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let path = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to is_absolute() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        Ok(Value::Bool(Path::new(&path).is_absolute()))
    }
    fn name(&self) -> &str {
        "is_absolute"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct RemoveFile;
impl KyroCallable for RemoveFile {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let path = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to remove_file() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        match std::fs::remove_file(&path) {
            Ok(_) => Ok(Value::Nil),
            Err(e) => Err(i.raise_error(
                "ValueError",
                &format!("Failed to delete file '{path}': {e}"),
                i.current_token.clone(),
            )),
        }
    }
    fn name(&self) -> &str {
        "remove_file"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct CopyFile;
impl KyroCallable for CopyFile {
    fn arity(&self) -> usize {
        2
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut iter = a.into_iter();
        let src = match iter.next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Source argument to copy() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        let dest = match iter.next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Destination argument to copy() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        match std::fs::copy(&src, &dest) {
            Ok(_) => Ok(Value::Nil),
            Err(e) => Err(i.raise_error(
                "ValueError",
                &format!("Failed to copy '{src}' to '{dest}': {e}"),
                i.current_token.clone(),
            )),
        }
    }
    fn name(&self) -> &str {
        "copy"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["src".to_string(), "dest".to_string()]
    }
}

pub struct RenameFile;
impl KyroCallable for RenameFile {
    fn arity(&self) -> usize {
        2
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut iter = a.into_iter();
        let old_path = match iter.next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "First argument to rename() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        let new_path = match iter.next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Second argument to rename() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        match std::fs::rename(&old_path, &new_path) {
            Ok(_) => Ok(Value::Nil),
            Err(e) => Err(i.raise_error(
                "ValueError",
                &format!("Failed to rename '{old_path}' to '{new_path}': {e}"),
                i.current_token.clone(),
            )),
        }
    }
    fn name(&self) -> &str {
        "rename"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["old_path".to_string(), "new_path".to_string()]
    }
}

pub struct CreateDir;
impl KyroCallable for CreateDir {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut iter = a.into_iter();
        let path = match iter.next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "First argument to create_dir() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        let recursive = iter
            .next()
            .map_or(false, |v| matches!(v, Value::Bool(true)));

        let result = if recursive {
            std::fs::create_dir_all(&path)
        } else {
            std::fs::create_dir(&path)
        };

        match result {
            Ok(_) => Ok(Value::Nil),
            Err(e) => Err(i.raise_error(
                "ValueError",
                &format!("Failed to create directory '{path}': {e}"),
                i.current_token.clone(),
            )),
        }
    }
    fn name(&self) -> &str {
        "create_dir"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string(), "recursive".to_string()]
    }
    fn default_value(&self, _i: &mut Interpreter, p: &str) -> Option<Result<Value, RuntimeError>> {
        if p == "recursive" {
            Some(Ok(Value::Bool(false)))
        } else {
            None
        }
    }
}

pub struct RemoveDir;
impl KyroCallable for RemoveDir {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut iter = a.into_iter();
        let path = match iter.next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "First argument to remove_dir() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        let recursive = iter
            .next()
            .map_or(false, |v| matches!(v, Value::Bool(true)));

        let result = if recursive {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_dir(&path)
        };

        match result {
            Ok(_) => Ok(Value::Nil),
            Err(e) => Err(i.raise_error(
                "ValueError",
                &format!("Failed to remove directory '{path}': {e}"),
                i.current_token.clone(),
            )),
        }
    }
    fn name(&self) -> &str {
        "remove_dir"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string(), "recursive".to_string()]
    }
    fn default_value(&self, _i: &mut Interpreter, p: &str) -> Option<Result<Value, RuntimeError>> {
        if p == "recursive" {
            Some(Ok(Value::Bool(false)))
        } else {
            None
        }
    }
}

pub struct ReadDir;
impl KyroCallable for ReadDir {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let path = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to read_dir() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        match std::fs::read_dir(&path) {
            Ok(entries) => {
                let list: Vec<Value> = entries
                    .filter_map(|entry| entry.ok())
                    .map(|entry| Value::String(entry.file_name().to_string_lossy().into_owned()))
                    .collect();
                Ok(Value::List(Rc::new(RefCell::new(list))))
            }
            Err(e) => Err(i.raise_error(
                "ValueError",
                &format!("Failed to read directory '{path}': {e}"),
                i.current_token.clone(),
            )),
        }
    }
    fn name(&self) -> &str {
        "read_dir"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct FileSize;
impl KyroCallable for FileSize {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let path = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to file_size() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        match std::fs::metadata(&path) {
            Ok(meta) => Ok(Value::Number(meta.len() as f64)),
            Err(e) => Err(i.raise_error(
                "ValueError",
                &format!("Failed to get metadata for '{path}': {e}"),
                i.current_token.clone(),
            )),
        }
    }
    fn name(&self) -> &str {
        "file_size"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct Canonicalize;
impl KyroCallable for Canonicalize {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let path = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to canonicalize() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        match std::fs::canonicalize(&path) {
            Ok(abs_path) => Ok(Value::String(abs_path.to_string_lossy().into_owned())),
            Err(e) => Err(i.raise_error(
                "ValueError",
                &format!("Failed to canonicalize path '{path}': {e}"),
                i.current_token.clone(),
            )),
        }
    }
    fn name(&self) -> &str {
        "canonicalize"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct ParentDir;
impl KyroCallable for ParentDir {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let path = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to parent_dir() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        match Path::new(&path).parent() {
            Some(p) => Ok(Value::String(p.to_string_lossy().into_owned())),
            None => Ok(Value::String(".".to_string())),
        }
    }
    fn name(&self) -> &str {
        "parent_dir"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct Filename;
impl KyroCallable for Filename {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let path = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to filename() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        match Path::new(&path).file_name() {
            Some(f) => Ok(Value::String(f.to_string_lossy().into_owned())),
            None => Ok(Value::String("".to_string())),
        }
    }
    fn name(&self) -> &str {
        "filename"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct Extension;
impl KyroCallable for Extension {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let path = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to extension() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        match Path::new(&path).extension() {
            Some(e) => Ok(Value::String(format!(".{}", e.to_string_lossy()))),
            None => Ok(Value::String("".to_string())),
        }
    }
    fn name(&self) -> &str {
        "extension"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct TempDir;
impl KyroCallable for TempDir {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        let dir = std::env::temp_dir();
        Ok(Value::String(dir.to_string_lossy().into_owned()))
    }
    fn name(&self) -> &str {
        "temp_dir"
    }
}

pub struct TempFile;
impl KyroCallable for TempFile {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let prefix = a
            .into_iter()
            .next()
            .map_or("kyro_tmp_".to_string(), |v| v.to_string());
        let mut temp_path = std::env::temp_dir();
        let unique_id = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        temp_path.push(format!("{prefix}{unique_id}.tmp"));
        let path_str = temp_path.to_string_lossy().into_owned();

        std::fs::write(&path_str, "").map_err(|e| {
            i.raise_error(
                "ValueError",
                &format!("Failed to create temp file '{path_str}': {e}"),
                i.current_token.clone(),
            )
        })?;

        Ok(Value::String(path_str))
    }
    fn name(&self) -> &str {
        "temp_file"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["prefix".to_string()]
    }
    fn default_value(&self, _i: &mut Interpreter, p: &str) -> Option<Result<Value, RuntimeError>> {
        if p == "prefix" {
            Some(Ok(Value::String("kyro_tmp_".to_string())))
        } else {
            None
        }
    }
}

pub struct ModifiedTime;
impl KyroCallable for ModifiedTime {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let path = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to modified_time() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };
        let meta = std::fs::metadata(&path).map_err(|e| {
            i.raise_error(
                "ValueError",
                &format!("Failed to get metadata for '{path}': {e}"),
                i.current_token.clone(),
            )
        })?;

        let mtime = meta.modified().map_err(|e| {
            i.raise_error(
                "ValueError",
                &format!("Failed to get modified time for '{path}': {e}"),
                i.current_token.clone(),
            )
        })?;

        let duration = mtime.duration_since(UNIX_EPOCH).map_err(|e| {
            i.raise_error(
                "ValueError",
                &format!("Time conversion error for '{path}': {e}"),
                i.current_token.clone(),
            )
        })?;

        Ok(Value::Number(duration.as_secs_f64()))
    }
    fn name(&self) -> &str {
        "modified_time"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct MetadataFn;
impl KyroCallable for MetadataFn {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let path = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to metadata() must be a string path.",
                    i.current_token.clone(),
                ));
            }
        };

        let meta = std::fs::metadata(&path).map_err(|e| {
            i.raise_error(
                "ValueError",
                &format!("Failed to read metadata for '{path}': {e}"),
                i.current_token.clone(),
            )
        })?;

        let mut map = HashMap::new();
        map.insert("size".to_string(), Value::Number(meta.len() as f64));
        map.insert("is_file".to_string(), Value::Bool(meta.is_file()));
        map.insert("is_dir".to_string(), Value::Bool(meta.is_dir()));
        map.insert("is_symlink".to_string(), Value::Bool(meta.is_symlink()));
        map.insert(
            "readonly".to_string(),
            Value::Bool(meta.permissions().readonly()),
        );

        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0.0, |d| d.as_secs_f64());
        map.insert("modified".to_string(), Value::Number(modified));

        let accessed = meta
            .accessed()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0.0, |d| d.as_secs_f64());
        map.insert("accessed".to_string(), Value::Number(accessed));

        let created = meta
            .created()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0.0, |d| d.as_secs_f64());
        map.insert("created".to_string(), Value::Number(created));

        Ok(Value::Dict(Rc::new(RefCell::new(map))))
    }

    fn name(&self) -> &str {
        "metadata"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}
