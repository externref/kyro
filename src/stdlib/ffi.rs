use crate::interpreter::{
    callable::KyroCallable,
    class::KyroClass,
    instance::KyroInstance,
    interpreter::Interpreter,
    runtime_error::RuntimeError,
    value::{Map, Value},
};
use std::{
    cell::RefCell,
    collections::HashMap,
    ffi::{CString, c_char},
    rc::Rc,
};

pub fn get_module() -> Value {
    let class = Rc::new(KyroClass {
        name: "ffi".to_string(),
        superclasses: Vec::new(),
        methods: HashMap::new(),
        class_variables: RefCell::new(Map::new()),
        doc: Some("This module contains functions for interacting with Foreign Function Interfaces (FFI), allowing kyro to dynamically load compiled C libraries and call their functions.".to_string()),
    });
    let mut fields = Map::new();
    fields.insert("__name__".to_string(), Value::String("std:ffi".to_string()));
    fields.insert("load".to_string(), Value::Callable(Rc::new(LoadFn)));

    let instance = KyroInstance { class, fields };
    Value::Instance(Rc::new(RefCell::new(instance)))
}

#[derive(Clone, Debug)]
pub enum FfiTypeSpec {
    Void,
    I32,
    F32,
    F64,
    U8,
    Bool,
    Pointer,
    Struct(Vec<FfiTypeSpec>),
}

impl FfiTypeSpec {
    pub fn parse(val: &Value, interpreter: &Interpreter) -> Result<Self, RuntimeError> {
        match val {
            Value::String(s) => match s.as_str() {
                "void" | "nil" => Ok(FfiTypeSpec::Void),
                "int" | "i32" => Ok(FfiTypeSpec::I32),
                "float" | "f32" => Ok(FfiTypeSpec::F32),
                "double" | "f64" => Ok(FfiTypeSpec::F64),
                "u8" | "char" => Ok(FfiTypeSpec::U8),
                "bool" => Ok(FfiTypeSpec::Bool),
                "string" | "pointer" | "ptr" => Ok(FfiTypeSpec::Pointer),
                _ => Err(interpreter.raise_error(
                    "TypeError",
                    &format!("Unknown FFI type name '{s}'."),
                    interpreter.current_token(),
                )),
            },
            Value::List(list_ref) => {
                let mut fields = Vec::new();
                for item in list_ref.borrow().iter() {
                    fields.push(FfiTypeSpec::parse(item, interpreter)?);
                }
                Ok(FfiTypeSpec::Struct(fields))
            }
            _ => Err(interpreter.raise_error(
                "TypeError",
                "Type specifier must be a string or a list representing a struct.",
                interpreter.current_token(),
            )),
        }
    }

    pub fn to_libffi_type(&self) -> libffi::middle::Type {
        match self {
            FfiTypeSpec::Void => libffi::middle::Type::void(),
            FfiTypeSpec::I32 => libffi::middle::Type::i32(),
            FfiTypeSpec::F32 => libffi::middle::Type::f32(),
            FfiTypeSpec::F64 => libffi::middle::Type::f64(),
            FfiTypeSpec::U8 | FfiTypeSpec::Bool => libffi::middle::Type::u8(),
            FfiTypeSpec::Pointer => libffi::middle::Type::pointer(),
            FfiTypeSpec::Struct(fields) => {
                let libffi_fields: Vec<_> = fields.iter().map(|f| f.to_libffi_type()).collect();
                libffi::middle::Type::structure(libffi_fields)
            }
        }
    }

    pub fn size_and_alignment(&self) -> (usize, usize) {
        match self {
            FfiTypeSpec::Void => (0, 1),
            FfiTypeSpec::U8 | FfiTypeSpec::Bool => (1, 1),
            FfiTypeSpec::I32 | FfiTypeSpec::F32 => (4, 4),
            FfiTypeSpec::F64 | FfiTypeSpec::Pointer => (8, 8),
            FfiTypeSpec::Struct(fields) => {
                let mut total_size = 0;
                let mut max_align = 1;
                for field in fields {
                    let (f_size, f_align) = field.size_and_alignment();
                    if f_align > max_align {
                        max_align = f_align;
                    }
                    total_size = (total_size + f_align - 1) & !(f_align - 1);
                    total_size += f_size;
                }
                total_size = (total_size + max_align - 1) & !(max_align - 1);
                (total_size, max_align)
            }
        }
    }
}

fn pack_value(
    spec: &FfiTypeSpec,
    val: &Value,
    buf: &mut Vec<u8>,
    c_strings: &mut Vec<CString>,
    interpreter: &Interpreter,
) -> Result<(), RuntimeError> {
    match (spec, val) {
        (FfiTypeSpec::I32, Value::Number(n)) => {
            buf.extend_from_slice(&(*n as i32).to_ne_bytes());
        }
        (FfiTypeSpec::F32, Value::Number(n)) => {
            buf.extend_from_slice(&(*n as f32).to_ne_bytes());
        }
        (FfiTypeSpec::F64, Value::Number(n)) => {
            buf.extend_from_slice(&(*n).to_ne_bytes());
        }
        (FfiTypeSpec::U8, Value::Number(n)) => {
            buf.push(*n as u8);
        }
        (FfiTypeSpec::Bool, Value::Bool(b)) => {
            buf.push(if *b { 1 } else { 0 });
        }
        (FfiTypeSpec::Bool, Value::Number(n)) => {
            buf.push(if *n != 0.0 { 1 } else { 0 });
        }
        (FfiTypeSpec::Pointer, Value::String(s)) => {
            let c_str = CString::new(s.as_str()).unwrap();
            let ptr = c_str.as_ptr() as usize;
            c_strings.push(c_str);
            buf.extend_from_slice(&ptr.to_ne_bytes());
        }
        (FfiTypeSpec::Pointer, Value::Number(n)) => {
            let ptr = *n as usize;
            buf.extend_from_slice(&ptr.to_ne_bytes());
        }
        (FfiTypeSpec::Pointer, Value::Nil) => {
            let ptr = 0usize;
            buf.extend_from_slice(&ptr.to_ne_bytes());
        }
        (FfiTypeSpec::Struct(fields), Value::List(list_ref)) => {
            let list = list_ref.borrow();
            if list.len() < fields.len() {
                return Err(interpreter.raise_error(
                    "TypeError",
                    &format!(
                        "Struct expects at least {} fields, but got {}.",
                        fields.len(),
                        list.len()
                    ),
                    interpreter.current_token(),
                ));
            }

            for (i, field_spec) in fields.iter().enumerate() {
                let (_, f_align) = field_spec.size_and_alignment();
                let padding = (f_align - (buf.len() % f_align)) % f_align;
                buf.extend(std::iter::repeat(0).take(padding));

                pack_value(field_spec, &list[i], buf, c_strings, interpreter)?;
            }

            let (_, max_align) = spec.size_and_alignment();
            let padding = (max_align - (buf.len() % max_align)) % max_align;
            buf.extend(std::iter::repeat(0).take(padding));
        }
        _ => {
            return Err(interpreter.raise_error(
                "TypeError",
                &format!("Value mismatch for type specifier '{:?}'.", spec),
                interpreter.current_token(),
            ));
        }
    }
    Ok(())
}

fn unpack_value(spec: &FfiTypeSpec, buf: &[u8], offset: &mut usize) -> Value {
    match spec {
        FfiTypeSpec::Void => Value::Nil,
        FfiTypeSpec::I32 => {
            let bytes: [u8; 4] = buf[*offset..*offset + 4].try_into().unwrap();
            *offset += 4;
            Value::Number(i32::from_ne_bytes(bytes) as f64)
        }
        FfiTypeSpec::F32 => {
            let bytes: [u8; 4] = buf[*offset..*offset + 4].try_into().unwrap();
            *offset += 4;
            Value::Number(f32::from_ne_bytes(bytes) as f64)
        }
        FfiTypeSpec::F64 => {
            let bytes: [u8; 8] = buf[*offset..*offset + 8].try_into().unwrap();
            *offset += 8;
            Value::Number(f64::from_ne_bytes(bytes))
        }
        FfiTypeSpec::U8 => {
            let val = buf[*offset];
            *offset += 1;
            Value::Number(val as f64)
        }
        FfiTypeSpec::Bool => {
            let val = buf[*offset];
            *offset += 1;
            Value::Bool(val != 0)
        }
        FfiTypeSpec::Pointer => {
            let bytes: [u8; std::mem::size_of::<usize>()] = buf
                [*offset..*offset + std::mem::size_of::<usize>()]
                .try_into()
                .unwrap();
            *offset += std::mem::size_of::<usize>();
            let ptr_val = usize::from_ne_bytes(bytes);
            if ptr_val == 0 {
                Value::Nil
            } else {
                Value::Number(ptr_val as f64)
            }
        }
        FfiTypeSpec::Struct(fields) => {
            let mut items = Vec::new();
            for field_spec in fields {
                let (_, f_align) = field_spec.size_and_alignment();
                let padding = (f_align - (*offset % f_align)) % f_align;
                *offset += padding;
                items.push(unpack_value(field_spec, buf, offset));
            }
            let (_, max_align) = spec.size_and_alignment();
            let padding = (max_align - (*offset % max_align)) % max_align;
            *offset += padding;
            Value::list(items)
        }
    }
}
pub struct LoadFn;

impl KyroCallable for LoadFn {
    fn arity(&self) -> usize {
        1
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments.into_iter().next().unwrap();
        let path = match first_arg {
            Value::String(s) => s,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Library path must be a string.",
                    interpreter.current_token(),
                ));
            }
        };

        let lib = unsafe { libloading::Library::new(&path) }.map_err(|e| {
            interpreter.raise_error(
                "IOError",
                &format!("Failed to load shared library '{path}': {e}"),
                interpreter.current_token(),
            )
        })?;

        let rc_lib = Rc::new(lib);

        let class = Rc::new(KyroClass {
            name: "FfiLibrary".to_string(),
            superclasses: Vec::new(),
            methods: HashMap::new(),
            class_variables: RefCell::new(Map::new()),
            doc: None,
        });

        let mut fields = Map::new();
        fields.insert(
            "bind".to_string(),
            Value::Callable(Rc::new(BindFn { library: rc_lib })),
        );

        let instance = KyroInstance { class, fields };
        Ok(Value::Instance(Rc::new(RefCell::new(instance))))
    }

    fn name(&self) -> &str {
        "load"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct BindFn {
    pub library: Rc<libloading::Library>,
}

impl KyroCallable for BindFn {
    fn arity(&self) -> usize {
        3
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut args_iter = arguments.into_iter();
        let first_arg = args_iter.next().unwrap();
        let second_arg = args_iter.next().unwrap();
        let third_arg = args_iter.next().unwrap();

        let name = match first_arg {
            Value::String(s) => s,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Function name must be a string.",
                    interpreter.current_token(),
                ));
            }
        };

        let return_spec = FfiTypeSpec::parse(&second_arg, interpreter)?;

        let raw_param_types = match third_arg {
            Value::List(list_ref) => list_ref,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Parameter types must be supplied as a list.",
                    interpreter.current_token(),
                ));
            }
        };

        let mut param_specs = Vec::new();
        for val in raw_param_types.borrow().iter() {
            param_specs.push(FfiTypeSpec::parse(val, interpreter)?);
        }

        let symbol_ptr = unsafe {
            let sym: libloading::Symbol<unsafe extern "C" fn()> =
                self.library.get(name.as_bytes()).map_err(|e| {
                    interpreter.raise_error(
                        "ValueError",
                        &format!("Failed to find C symbol '{name}': {e}"),
                        interpreter.current_token(),
                    )
                })?;
            *sym as *const ()
        };

        Ok(Value::Callable(Rc::new(FfiFunction {
            _library: self.library.clone(),
            symbol_ptr,
            name,
            return_spec,
            param_specs,
        })))
    }

    fn name(&self) -> &str {
        "bind"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec![
            "name".to_string(),
            "return_type".to_string(),
            "param_types".to_string(),
        ]
    }
}

pub struct FfiFunction {
    pub _library: Rc<libloading::Library>,
    pub symbol_ptr: *const (),
    pub name: String,
    pub return_spec: FfiTypeSpec,
    pub param_specs: Vec<FfiTypeSpec>,
}

impl KyroCallable for FfiFunction {
    fn arity(&self) -> usize {
        self.param_specs.len()
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        if arguments.len() != self.param_specs.len() {
            return Err(interpreter.raise_error(
                "TypeError",
                &format!(
                    "FFI function '{}' expected {} arguments but got {}.",
                    self.name,
                    self.param_specs.len(),
                    arguments.len()
                ),
                interpreter.current_token(),
            ));
        }

        let ffi_params: Vec<_> = self
            .param_specs
            .iter()
            .map(|s| s.to_libffi_type())
            .collect();
        let ffi_ret = self.return_spec.to_libffi_type();
        let cif = libffi::middle::Cif::new(ffi_params, ffi_ret);

        let mut arg_buffers: Vec<Vec<u8>> = Vec::with_capacity(self.param_specs.len());
        let mut c_strings: Vec<CString> = Vec::new();

        for (i, val) in arguments.into_iter().enumerate() {
            let spec = &self.param_specs[i];
            let mut buf = Vec::new();
            pack_value(spec, &val, &mut buf, &mut c_strings, interpreter)?;
            arg_buffers.push(buf);
        }

        let str_ptrs: Vec<*const c_char> = c_strings.iter().map(|s| s.as_ptr()).collect();

        let mut ffi_args: Vec<libffi::middle::Arg> = Vec::with_capacity(self.param_specs.len());
        let mut mem_idx = 0;
        let mut str_idx = 0;

        for spec in &self.param_specs {
            match spec {
                FfiTypeSpec::Pointer if str_idx < str_ptrs.len() => {
                    ffi_args.push(libffi::middle::Arg::new(&str_ptrs[str_idx]));
                    str_idx += 1;
                }
                _ => {
                    if mem_idx < arg_buffers.len() {
                        ffi_args.push(libffi::middle::Arg::new(&arg_buffers[mem_idx][0]));
                        mem_idx += 1;
                    }
                }
            }
        }

        let code_ptr = libffi::middle::CodePtr(self.symbol_ptr as *mut _);

        let result_value = unsafe {
            match &self.return_spec {
                FfiTypeSpec::Void => {
                    cif.call::<()>(code_ptr, &ffi_args);
                    Value::Nil
                }
                FfiTypeSpec::I32 => {
                    let res = cif.call::<i32>(code_ptr, &ffi_args);
                    Value::Number(res as f64)
                }
                FfiTypeSpec::F32 => {
                    let res = cif.call::<f32>(code_ptr, &ffi_args);
                    Value::Number(res as f64)
                }
                FfiTypeSpec::F64 => {
                    let res = cif.call::<f64>(code_ptr, &ffi_args);
                    Value::Number(res)
                }
                FfiTypeSpec::Bool => {
                    let res = cif.call::<u8>(code_ptr, &ffi_args);
                    Value::Bool(res != 0)
                }
                FfiTypeSpec::U8 => {
                    let res = cif.call::<u8>(code_ptr, &ffi_args);
                    Value::Number(res as f64)
                }
                FfiTypeSpec::Pointer => {
                    let res = cif.call::<*const c_char>(code_ptr, &ffi_args);
                    if res.is_null() {
                        Value::Nil
                    } else {
                        Value::Number(res as usize as f64)
                    }
                }
                FfiTypeSpec::Struct(_) => {
                    let (ret_size, _) = self.return_spec.size_and_alignment();
                    let mut ret_buf = vec![0u8; ret_size];

                    match ret_size {
                        0..=4 => {
                            let res = cif.call::<[u8; 4]>(code_ptr, &ffi_args);
                            ret_buf.copy_from_slice(&res[..ret_size]);
                        }
                        5..=8 => {
                            let res = cif.call::<[u8; 8]>(code_ptr, &ffi_args);
                            ret_buf.copy_from_slice(&res[..ret_size]);
                        }
                        9..=16 => {
                            let res = cif.call::<[u8; 16]>(code_ptr, &ffi_args);
                            ret_buf.copy_from_slice(&res[..ret_size]);
                        }
                        17..=24 => {
                            let res = cif.call::<[u8; 24]>(code_ptr, &ffi_args);
                            ret_buf.copy_from_slice(&res[..ret_size]);
                        }
                        _ => {
                            let res = cif.call::<[u8; 64]>(code_ptr, &ffi_args);
                            ret_buf.copy_from_slice(&res[..ret_size.min(64)]);
                        }
                    }

                    let mut offset = 0;
                    unpack_value(&self.return_spec, &ret_buf, &mut offset)
                }
            }
        };

        Ok(result_value)
    }

    fn name(&self) -> &str {
        &self.name
    }
}
