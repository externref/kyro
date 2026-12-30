use crate::{
    bundle::Bundle,
    diagnostics::TraceEntry,
    interpreter::{
        callable::KyroCallable,
        chunk::{BinaryOp, Op, Proto},
        class::{KyroClass, Member},
        environment::{EnvRef, Environment},
        function::{KyroFunction, Upvalue, UpvalueRef},
        gc::{Node, Visit},
        instance::KyroInstance,
        runtime_error::RuntimeError,
        task::{Context, EventLoop, Task},
        value::{Map, Slice, Value},
    },
    parser::tokens::{Token, TokenType},
    primitives,
    project::Libraries,
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

static VERSION: &str = include_str!("../.version");

const MAX_FRAMES: usize = 10_000;
pub const MAX_NATIVE_DEPTH: usize = 200;

type Result<T, E = RuntimeError> = std::result::Result<T, E>;

pub struct Frame {
    proto: Rc<Proto>,
    upvalues: Rc<[UpvalueRef]>,
    globals: EnvRef,
    ip: usize,
    base: usize,
    floor: usize,
    instance: Option<Value>,
}

pub struct Handler {
    frames: usize,
    stack: usize,
    target: usize,
    first_local: usize,
}

pub struct Interpreter {
    pub bundle: Bundle,
    pub libraries: Libraries,
    pub project_script: Option<String>,
    pub modules: HashMap<String, Value>,
    pub loading_modules: Vec<String>,
    pub(super) stack: Vec<Value>,
    pub(super) frame: Frame,
    pub(super) frames: Vec<Frame>,
    pub(super) handlers: Vec<Handler>,
    pub(super) open_upvalues: Vec<(usize, UpvalueRef)>,
    pub(super) native_depth: usize,
    pub(super) builtins: EnvRef,
    pub(super) event_loop: EventLoop,
    pub(super) awaiting: Option<Rc<Task>>,
}

impl Frame {
    pub fn idle(globals: EnvRef) -> Self {
        Self {
            proto: Rc::new(Proto::default()),
            upvalues: Rc::new([]),
            globals,
            ip: 0,
            base: 0,
            floor: 0,
            instance: None,
        }
    }
}

// __getattribute__ similar to python's getattr to get values of properties from classes,
// can be overrided in a class to override behaviour, this functions as the getter by default
pub struct RawGetAttributeFn {
    pub instance: Rc<RefCell<KyroInstance>>,
}

impl KyroCallable for RawGetAttributeFn {
    fn arity(&self) -> usize {
        1
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let name = match arguments.into_iter().next().unwrap() {
            Value::String(s) => s,
            val => val.to_string(),
        };
        interpreter.get_raw_attribute(self.instance.clone(), &name)
    }

    fn name(&self) -> &str {
        "__getattribute__"
    }

    fn trace(&self, visit: &mut Visit) {
        visit(Node::Instance(self.instance.clone()));
    }
}

// similar to above, overrides updates/sets of a class
pub struct RawSetAttributeFn {
    pub instance: Rc<RefCell<KyroInstance>>,
}

impl KyroCallable for RawSetAttributeFn {
    fn arity(&self) -> usize {
        2
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut iter = arguments.into_iter();
        let name = match iter.next().unwrap() {
            Value::String(s) => s,
            val => val.to_string(),
        };
        let val = iter.next().unwrap();
        interpreter.set_raw_attribute(self.instance.clone(), &name, val)
    }

    fn name(&self) -> &str {
        "__setattribute__"
    }

    fn trace(&self, visit: &mut Visit) {
        visit(Node::Instance(self.instance.clone()));
    }
}

impl Interpreter {
    pub fn new() -> Self {
        let mut env = Environment::new();

        env.define(
            "__version__".to_string(),
            Value::String(VERSION.to_string()),
        );
        env.define(
            "use".to_string(),
            Value::Callable(Rc::new(crate::stdlib::Use)),
        );
        env.define(
            "__name__".to_string(),
            Value::String("__main__".to_string()),
        );
        env.define(
            "id".to_string(),
            Value::Callable(Rc::new(crate::stdlib::IdFn)),
        );
        env.define(
            "dir".to_string(),
            Value::Callable(Rc::new(crate::stdlib::DirFn)),
        );
        env.define(
            "is_instance".to_string(),
            Value::Callable(Rc::new(crate::stdlib::IsInstanceFn)),
        );
        env.define(
            "type_of".to_string(),
            Value::Callable(Rc::new(crate::stdlib::TypeOfFn)),
        );
        env.define(
            "range".to_string(),
            Value::Callable(Rc::new(crate::stdlib::RangeFn)),
        );

        let builtins = Rc::new(RefCell::new(env));
        Self {
            bundle: Bundle::default(),
            libraries: Libraries::default(),
            project_script: None,
            modules: HashMap::new(),
            loading_modules: Vec::new(),
            stack: Vec::new(),
            frame: Frame::idle(builtins.clone()),
            frames: Vec::new(),
            handlers: Vec::new(),
            open_upvalues: Vec::new(),
            native_depth: 0,
            builtins,
            event_loop: EventLoop::new(),
            awaiting: None,
        }
    }

    pub fn globals(&self) -> EnvRef {
        self.frame.globals.clone()
    }

    pub fn current_token(&self) -> Token {
        let proto = &self.frame.proto;
        proto
            .positions
            .get(self.frame.ip.saturating_sub(1))
            .map(|&position| proto.tokens[position as usize].clone())
            .unwrap_or_else(Token::unknown)
    }

    pub fn run_script(&mut self, script: Rc<Proto>, globals: EnvRef) -> Result<()> {
        let function = KyroFunction::new(script, Rc::new([]), Rc::new([]), globals);
        self.call_function(&function, Vec::new())?;
        Ok(())
    }

    pub fn call_function(
        &mut self,
        function: &KyroFunction,
        arguments: Vec<Value>,
    ) -> Result<Value> {
        if self.native_depth >= MAX_NATIVE_DEPTH {
            return Err(self.recursion_error());
        }
        let depth = self.frames.len();
        self.native_depth += 1;
        let result = self
            .begin_call(function, arguments)
            .and_then(|_| self.run(depth));
        self.native_depth -= 1;
        result
    }

    pub fn get_raw_attribute(
        &mut self,
        instance: Rc<RefCell<KyroInstance>>,
        name: &str,
    ) -> Result<Value> {
        let value = self.find_attribute(&instance, name)?;
        match &value {
            Value::Callable(function) if function.is_property() => {
                function.clone().call(self, Vec::new())
            }
            _ => Ok(value),
        }
    }

    fn find_attribute(&self, instance: &Rc<RefCell<KyroInstance>>, name: &str) -> Result<Value> {
        let borrowed = instance.borrow();
        let class = &borrowed.class;

        if name == "__class__" {
            return Ok(Value::Class(class.clone()));
        }
        if name == "__doc__" {
            return Ok(doc_value(class.doc.as_deref()));
        }
        if let Some(value) = borrowed.fields.get(name) {
            return Ok(value.clone());
        }
        match class.find_member(name) {
            Some(Member::Method(method)) => {
                return Ok(Value::Callable(Rc::new(method.bind(instance.clone()))));
            }
            Some(Member::Variable(value)) => return Ok(value),
            None => {}
        }

        Err(self.error("AttributeError", &format!("Undefined property '{name}'.")))
    }

    pub fn set_raw_attribute(
        &mut self,
        instance: Rc<RefCell<KyroInstance>>,
        name: &str,
        value: Value,
    ) -> Result<Value, RuntimeError> {
        instance
            .borrow_mut()
            .fields
            .insert(name.to_string(), value.clone());
        Ok(value)
    }

    pub fn stringify(&mut self, value: &Value) -> String {
        match value {
            Value::Instance(instance) => {
                let class_name = instance.borrow().class.name.clone();
                let msg_opt = instance.borrow().fields.get("message").cloned();

                let method_opt = instance.borrow().class.find_method("__str__");
                if let Some(method) = method_opt {
                    let bound = method.bind(instance.clone());
                    if let Ok(res) = bound.call(self, Vec::new()) {
                        return res.to_string();
                    }
                }

                if let Some(Value::String(msg)) = msg_opt {
                    return format!("{class_name}: {msg}");
                }

                format!("<instance {}>", class_name)
            }
            Value::Class(class) => {
                format!("<class {}>", class.name)
            }
            _ => value.to_string(),
        }
    }

    pub fn raise_error(&self, class_name: &str, message: &str, token: Token) -> RuntimeError {
        let class = self.frame.globals.borrow().get(class_name);
        let value = if let Some(Value::Class(class)) = class {
            let fields = Map::from([("message".to_string(), Value::String(message.to_string()))]);
            Value::Instance(KyroInstance::create(class, fields))
        } else {
            Value::String(format!("{class_name}: {message}"))
        };

        RuntimeError::new(token, value)
    }

    pub(super) fn error(&self, class_name: &str, message: &str) -> RuntimeError {
        self.raise_error(class_name, message, self.current_token())
    }

    fn undefined_variable(&self, name: &Token) -> RuntimeError {
        self.raise_error(
            "ValueError",
            &format!("Undefined variable '{}'.", name.lexeme),
            name.clone(),
        )
    }

    pub(super) fn recursion_error(&self) -> RuntimeError {
        self.error("Exception", "Maximum recursion depth exceeded.")
    }

    fn push(&mut self, value: Value) {
        self.stack.push(value);
    }

    fn pop(&mut self) -> Value {
        self.stack.pop().expect("a value on the stack")
    }

    fn pop_many(&mut self, count: usize) -> Vec<Value> {
        self.stack.split_off(self.stack.len() - count)
    }

    fn peek(&self) -> &Value {
        self.stack.last().expect("a value on the stack")
    }

    fn local(&mut self, slot: u32) -> &mut Value {
        &mut self.stack[self.frame.base + slot as usize]
    }

    fn capture(&mut self, index: usize) -> UpvalueRef {
        let position = self
            .open_upvalues
            .binary_search_by_key(&index, |(open, _)| *open);
        match position {
            Ok(position) => self.open_upvalues[position].1.clone(),
            Err(position) => {
                let upvalue = Upvalue::create(index);
                self.open_upvalues
                    .insert(position, (index, upvalue.clone()));
                upvalue
            }
        }
    }

    fn close_upvalues(&mut self, from: usize) {
        while let Some((index, upvalue)) = self.open_upvalues.pop_if(|(index, _)| *index >= from) {
            *upvalue.borrow_mut() = Upvalue::Closed(self.stack[index].clone());
        }
    }

    fn enter(&mut self, function: &KyroFunction, callee: usize) -> Result<()> {
        if self.frames.len() >= MAX_FRAMES {
            return Err(self.recursion_error());
        }
        let proto = &function.proto;
        let instance = function.bound_instance.clone().map(Value::Instance);

        let mut base = callee + 1;
        if let (Some(instance), false) = (&instance, proto.params.is_empty()) {
            self.stack[callee] = instance.clone();
            base = callee;
        }
        self.stack.truncate(base + proto.params.len());

        while self.stack.len() < base + proto.params.len() {
            let param = &proto.params[self.stack.len() - base];
            let value = match function.default_value(self, &param.name) {
                Some(value) => value?,
                None => Value::Undefined,
            };
            self.push(value);
        }

        self.stack
            .resize(base + proto.slots as usize, Value::Undefined);
        if let (Some(slot), Some(instance)) = (proto.self_slot, &instance) {
            self.stack[base + slot as usize] = instance.clone();
        }

        let mut frame = Frame {
            proto: proto.clone(),
            upvalues: function.upvalues.clone(),
            globals: function.globals.clone(),
            ip: 0,
            base,
            floor: callee,
            instance: instance.filter(|_| proto.is_initializer),
        };
        if proto.is_async {
            frame.base -= callee;
            frame.floor = 0;
            let context = Context {
                stack: self.stack.split_off(callee),
                frame,
                frames: vec![Frame::idle(self.builtins.clone())],
                handlers: Vec::new(),
                open_upvalues: Vec::new(),
            };
            let task = self.spawn_function(&proto.name, context)?;
            self.push(Value::Task(task));
            return Ok(());
        }
        self.frames.push(std::mem::replace(&mut self.frame, frame));
        Ok(())
    }

    fn begin_call(&mut self, function: &KyroFunction, arguments: Vec<Value>) -> Result<()> {
        if let Some(delegate) = &function.decorated_delegate {
            let mut full = Vec::new();
            full.extend(function.bound_instance.clone().map(Value::Instance));
            full.extend(arguments);
            return self.begin_callable(delegate, full);
        }
        let callee = self.stack.len();
        self.push(Value::Nil);
        self.stack.extend(arguments);
        let result = self.enter(function, callee);
        if result.is_err() {
            self.stack.truncate(callee);
        }
        result
    }

    fn begin_callable(
        &mut self,
        callable: &Rc<dyn KyroCallable>,
        arguments: Vec<Value>,
    ) -> Result<()> {
        match callable.as_function() {
            Some(function) => self.begin_call(function, arguments),
            None => {
                let result = callable.call(self, arguments)?;
                self.push(result);
                Ok(())
            }
        }
    }

    fn call_value(
        &mut self,
        count: usize,
        names: Option<&[Option<Token>]>,
        paren: Option<&Token>,
    ) -> Result<()> {
        let callee = self.stack.len() - count - 1;

        match self.stack[callee].clone() {
            Value::Callable(callable) => {
                if let Some(function) = callable.as_function() {
                    if names.is_none() && function.accepts_directly(count) {
                        return self.enter(function, callee);
                    }
                }
                let arguments = self.pop_many(count);
                self.stack.pop();
                let arguments = self.match_arguments(&*callable, arguments, names, paren)?;
                self.begin_callable(&callable, arguments)
            }
            Value::Class(class) => {
                let instance = KyroInstance::create(class.clone(), Map::new());

                let Some(initializer) = class.find_method("__init__") else {
                    if count > 0 {
                        return Err(self.raise_error(
                            "TypeError",
                            "Expected 0 arguments but got some.",
                            paren.cloned().unwrap_or_else(|| self.current_token()),
                        ));
                    }
                    self.stack[callee] = Value::Instance(instance);
                    return Ok(());
                };

                let initializer = initializer.bind(instance.clone());
                if names.is_none() && initializer.accepts_directly(count) {
                    return self.enter(&initializer, callee);
                }
                let arguments = self.pop_many(count);
                self.stack.pop();
                let arguments = self.match_arguments(&initializer, arguments, names, paren)?;
                if initializer.decorated_delegate.is_some() {
                    self.call_function(&initializer, arguments)?;
                    self.push(Value::Instance(instance));
                    Ok(())
                } else {
                    self.begin_call(&initializer, arguments)
                }
            }
            Value::Instance(instance) => {
                let method = instance.borrow().class.find_method("__call__");
                let Some(method) = method else {
                    let class_name = instance.borrow().class.name.clone();
                    return Err(self.raise_error(
                        "TypeError",
                        &format!("Instance of '{class_name}' is not callable."),
                        paren.cloned().unwrap_or_else(|| self.current_token()),
                    ));
                };
                self.stack[callee] = Value::Callable(Rc::new(method.bind(instance)));
                self.call_value(count, names, paren)
            }
            _ => Err(self.raise_error(
                "TypeError",
                "Can only call functions, classes, and callable instances.",
                paren.cloned().unwrap_or_else(|| self.current_token()),
            )),
        }
    }

    pub fn call_with_names(
        &mut self,
        callee: Value,
        arguments: Vec<(Option<String>, Value)>,
    ) -> Result<Value> {
        if self.native_depth >= MAX_NATIVE_DEPTH {
            return Err(self.recursion_error());
        }
        let token = self.current_token();
        let depth = self.frames.len();
        let bottom = self.stack.len();
        let count = arguments.len();
        let mut names = Vec::with_capacity(count);
        self.push(callee);
        for (name, value) in arguments {
            names.push(name.map(|name| token.replaced(TokenType::Identifier, &name)));
            self.push(value);
        }

        self.native_depth += 1;
        let result = self
            .call_value(count, Some(&names), Some(&token))
            .and_then(|_| match self.frames.len() > depth {
                true => self.run(depth),
                false => Ok(self.pop()),
            });
        self.native_depth -= 1;
        if result.is_err() {
            self.stack.truncate(bottom);
        }
        result
    }

    fn match_arguments(
        &mut self,
        callable: &dyn KyroCallable,
        arguments: Vec<Value>,
        names: Option<&[Option<Token>]>,
        paren: Option<&Token>,
    ) -> Result<Vec<Value>> {
        let paren = |vm: &Self| paren.cloned().unwrap_or_else(|| vm.current_token());
        let all_params = callable.parameter_names();

        if all_params.is_empty() {
            if let Some(name) = names.iter().copied().flatten().flatten().next() {
                return Err(self.raise_error(
                    "TypeError",
                    &format!(
                        "Keyword arguments are not supported by function '{}'.",
                        callable.name()
                    ),
                    name.clone(),
                ));
            }
            if arguments.len() != callable.arity() {
                return Err(self.raise_error(
                    "TypeError",
                    &format!(
                        "Expected {} arguments but got {}.",
                        callable.arity(),
                        arguments.len()
                    ),
                    paren(self),
                ));
            }
            return Ok(arguments);
        }

        let params = &all_params[usize::from(callable.is_bound())..];
        let mut matched: Vec<Option<Value>> = vec![None; params.len()];
        let mut positional = 0;

        for (i, argument) in arguments.into_iter().enumerate() {
            let index = match names.and_then(|names| names[i].as_ref()) {
                None => {
                    if positional >= params.len() {
                        return Err(self.raise_error(
                            "TypeError",
                            &format!(
                                "Too many positional arguments passed to function '{}'.",
                                callable.name()
                            ),
                            paren(self),
                        ));
                    }
                    positional += 1;
                    positional - 1
                }
                Some(name) => {
                    let index = params.iter().position(|param| *param == name.lexeme);
                    let message = match index {
                        Some(index) if matched[index].is_none() => {
                            matched[index] = Some(argument);
                            continue;
                        }
                        Some(_) => {
                            format!("Duplicate value provided for argument '{}'.", name.lexeme)
                        }
                        None => format!(
                            "Unknown keyword argument '{}' on function '{}'.",
                            name.lexeme,
                            callable.name()
                        ),
                    };
                    return Err(self.raise_error("TypeError", &message, name.clone()));
                }
            };
            matched[index] = Some(argument);
        }

        let mut result = Vec::with_capacity(params.len());
        for (param, value) in params.iter().zip(matched) {
            result.push(match value {
                Some(value) => value,
                None => match callable.default_value(self, param) {
                    Some(value) => value?,
                    None => {
                        return Err(self.raise_error(
                            "TypeError",
                            &format!(
                                "Missing required argument '{param}' for function '{}'.",
                                callable.name()
                            ),
                            paren(self),
                        ));
                    }
                },
            });
        }
        Ok(result)
    }

    fn call_method(&mut self, index: u32) -> Result<()> {
        let proto = self.frame.proto.clone();
        let call = &proto.method_calls[index as usize];
        let name = &proto.tokens[proto.positions[self.frame.ip - 1] as usize];
        let count = call.args as usize;
        let callee = self.stack.len() - count - 1;

        let object = self.stack[callee].clone();
        if let Value::Instance(instance) = &object {
            let class = instance.borrow().class.clone();
            let is_plain = class.find_method("__getattribute__").is_none()
                && !instance.borrow().fields.contains_key(&name.lexeme);
            if is_plain && call.keywords.is_none() {
                if let Some(Member::Method(method)) = class.find_member(&name.lexeme) {
                    let method = method.bind(instance.clone());
                    if !method.is_property() && method.accepts_directly(count) {
                        return self.enter(&method, callee);
                    }
                }
            }
        }

        self.stack[callee] = self.attribute(object, name)?;
        self.call_value(count, call.keywords.as_deref(), Some(&call.paren))
    }

    fn begin_operator(
        &mut self,
        value: &Value,
        method: &str,
        arguments: &[&Value],
    ) -> Result<bool> {
        let Some(method) = find_operator(value, method) else {
            return Ok(false);
        };
        self.begin_call(&method, arguments.iter().copied().cloned().collect())?;
        Ok(true)
    }

    pub fn attribute(&mut self, object: Value, name: &Token) -> Result<Value> {
        match object {
            Value::Instance(instance) => {
                let getter = instance.borrow().class.find_method("__getattribute__");
                match getter {
                    Some(getter) if name.lexeme != "__getattribute__" => {
                        let getter = getter.bind(instance);
                        self.call_function(&getter, vec![Value::String(name.lexeme.clone())])
                    }
                    _ => self.get_raw_attribute(instance, &name.lexeme),
                }
            }
            Value::List(list) => primitives::get_list_method(self, list, name),
            Value::Dict(dict) => primitives::get_dict_method(self, dict, name),
            Value::String(s) => primitives::get_string_method(self, s, name),
            Value::Number(n) => primitives::get_number_method(self, n, name),
            Value::Task(task) => primitives::get_task_method(self, task, name),
            Value::Callable(callable) => match name.lexeme.as_str() {
                "__name__" => Ok(Value::String(callable.name().to_string())),
                "__doc__" => Ok(doc_value(callable.doc())),
                _ => Err(self.raise_error(
                    "AttributeError",
                    &format!("Undefined property '{}' on callable.", name.lexeme),
                    name.clone(),
                )),
            },
            Value::Class(class) => {
                if name.lexeme == "__name__" {
                    return Ok(Value::String(class.name.clone()));
                }
                if name.lexeme == "__doc__" {
                    return Ok(doc_value(class.doc.as_deref()));
                }
                if let Some(value) = class.class_variables.borrow().get(&name.lexeme) {
                    return Ok(value.clone());
                }
                match class.find_member(&name.lexeme) {
                    Some(Member::Method(method)) if method.is_property() => {
                        method.call(self, Vec::new())
                    }
                    Some(Member::Method(method)) => Ok(Value::Callable(Rc::new(method))),
                    Some(Member::Variable(value)) => Ok(value),
                    None => Err(self.raise_error(
                        "AttributeError",
                        &format!("Undefined property '{}' on class.", name.lexeme),
                        name.clone(),
                    )),
                }
            }
            _ => Err(self.raise_error(
                "TypeError",
                "Only instances, lists, dictionaries, strings, and numbers have properties.",
                name.clone(),
            )),
        }
    }

    pub fn set_attribute(&mut self, object: Value, name: &Token, value: Value) -> Result<Value> {
        let Value::Instance(instance) = object else {
            return Err(self.raise_error("TypeError", "Only instances have fields.", name.clone()));
        };
        let setter = instance.borrow().class.find_method("__setattribute__");
        match setter {
            Some(setter) if name.lexeme != "__setattribute__" => {
                let arguments = vec![Value::String(name.lexeme.clone()), value.clone()];
                self.call_function(&setter.bind(instance), arguments)?;
                Ok(value)
            }
            _ => self.set_raw_attribute(instance, &name.lexeme, value),
        }
    }

    fn super_method(&mut self, name: &Token) -> Result<Value> {
        let superclass = match self.pop() {
            Value::Class(class) => Some(class),
            _ => None,
        };
        let Value::Instance(instance) = self.pop() else {
            return Err(self.raise_error(
                "TypeError",
                "'super' requires 'self' to be an instance.",
                name.clone(),
            ));
        };

        let member = superclass
            .as_ref()
            .and_then(|class| class.find_member(&name.lexeme));
        match member {
            Some(Member::Method(method)) => {
                let method = method.bind(instance);
                if method.is_property() {
                    return method.call(self, Vec::new());
                }
                return Ok(Value::Callable(Rc::new(method)));
            }
            Some(Member::Variable(value)) => return Ok(value),
            None => {}
        }
        match name.lexeme.as_str() {
            "__getattribute__" => Ok(Value::Callable(Rc::new(RawGetAttributeFn { instance }))),
            "__setattribute__" => Ok(Value::Callable(Rc::new(RawSetAttributeFn { instance }))),
            _ if superclass.is_none() => {
                Err(self.raise_error("AttributeError", "No superclass available.", name.clone()))
            }
            _ => Err(self.raise_error(
                "AttributeError",
                &format!("Undefined property '{}'.", name.lexeme),
                name.clone(),
            )),
        }
    }

    fn checked_index(&self, index: f64, len: usize, kind: &str) -> Result<usize> {
        if index < 0.0 || index as usize >= len {
            return Err(self.error("IndexError", &format!("{kind} index out of bounds.")));
        }
        Ok(index as usize)
    }

    fn slice_indices(&self, slice: &Slice, len: usize) -> Result<Vec<usize>> {
        let len = len as i64;
        let step = slice.step.unwrap_or(1.0) as i64;
        if step == 0 {
            return Err(self.error("ValueError", "Slice step cannot be zero."));
        }
        let clamp = |index: f64| {
            if index < 0.0 {
                (len + index as i64).max(0)
            } else {
                (index as i64).min(len)
            }
        };

        let mut indices = Vec::new();
        if step > 0 {
            let mut index = slice.start.map_or(0, clamp);
            let end = slice.end.map_or(len, clamp);
            while index < end {
                indices.push(index as usize);
                index = index.saturating_add(step);
            }
        } else {
            let mut index = slice.start.map_or(len - 1, clamp).min(len - 1);
            let end = slice.end.map_or(-1, clamp);
            while index > end {
                indices.push(index as usize);
                index = index.saturating_add(step);
            }
        }
        Ok(indices)
    }

    fn get_index(&mut self) -> Result<()> {
        let index = self.pop();
        let object = self.pop();

        let value = match object {
            Value::List(list) => {
                let list = list.borrow();
                match index {
                    Value::Number(n) => list[self.checked_index(n, list.len(), "List")?].clone(),
                    Value::Slice(slice) => {
                        let indices = self.slice_indices(&slice, list.len())?;
                        Value::list(indices.into_iter().map(|i| list[i].clone()).collect())
                    }
                    _ => {
                        let message = "List index must be a number or slice.";
                        return Err(self.error("TypeError", message));
                    }
                }
            }
            Value::Dict(dict) => {
                let key = dict_key(index);
                dict.borrow().get(&key).cloned().unwrap_or(Value::Nil)
            }
            Value::String(s) => {
                let chars: Vec<char> = s.chars().collect();
                match index {
                    Value::Number(n) => {
                        let index = self.checked_index(n, chars.len(), "String")?;
                        Value::String(chars[index].to_string())
                    }
                    Value::Slice(slice) => {
                        let indices = self.slice_indices(&slice, chars.len())?;
                        Value::String(indices.into_iter().map(|i| chars[i]).collect())
                    }
                    _ => {
                        let message = "String index must be a number or slice.";
                        return Err(self.error("TypeError", message));
                    }
                }
            }
            Value::Instance(_) => {
                if self.begin_operator(&object, "__getitem__", &[&index])? {
                    return Ok(());
                }
                let message = "Instance does not support subscript indexing.";
                return Err(self.error("TypeError", message));
            }
            _ => {
                return Err(self.error(
                    "TypeError",
                    "Only lists, dictionaries, strings, and custom instances support subscript indexing.",
                ));
            }
        };
        self.push(value);
        Ok(())
    }

    fn set_index(&mut self, object: Value, index: Value, value: Value) -> Result<()> {
        match &object {
            Value::List(list) => {
                let Value::Number(n) = index else {
                    return Err(self.error("TypeError", "List index must be a number."));
                };
                let mut list = list.borrow_mut();
                let index = self.checked_index(n, list.len(), "List")?;
                list[index] = value;
            }
            Value::Dict(dict) => {
                let key = dict_key(index);
                dict.borrow_mut().insert(key, value);
            }
            Value::Instance(_) => {
                let Some(method) = find_operator(&object, "__setitem__") else {
                    let message = "Instance does not support subscript assignment.";
                    return Err(self.error("TypeError", message));
                };
                self.call_function(&method, vec![index, value])?;
            }
            _ => {
                return Err(self.error(
                    "TypeError",
                    "Only lists, dictionaries, and custom instances support subscript assignment.",
                ));
            }
        }
        Ok(())
    }

    fn binary(&mut self, op: BinaryOp) -> Result<()> {
        use Value::{Bool, List, Number, String};

        let right = self.pop();
        let left = self.pop();

        if let Value::Instance(_) = &left {
            if self.begin_operator(&left, operator_method(op), &[&right])? {
                return Ok(());
            }
            if op == BinaryOp::NotEqual {
                if let Some(method) = find_operator(&left, "__eq__") {
                    let equal = self.call_function(&method, vec![right])?;
                    self.push(Bool(!is_truthy(&equal)));
                    return Ok(());
                }
            }
        }

        let result = match (op, left, right) {
            (BinaryOp::Equal, left, right) => Bool(is_equal(&left, &right)),
            (BinaryOp::NotEqual, left, right) => Bool(!is_equal(&left, &right)),
            (BinaryOp::Mod, Number(_), Number(0.0)) => {
                return Err(self.error("ValueError", "Modulo division by zero."));
            }
            (_, Number(a), Number(b)) => number_op(op, a, b),
            (BinaryOp::Add, String(a), String(b)) => String(a + &b),
            (BinaryOp::Add, List(a), List(b)) => {
                let mut joined = a.borrow().clone();
                joined.extend_from_slice(&b.borrow());
                Value::list(joined)
            }
            (BinaryOp::Add, ..) => {
                let message = "Operands must be two numbers, two strings, or two lists.";
                return Err(self.error("TypeError", message));
            }
            _ => return Err(self.error("TypeError", "Operands must be numbers.")),
        };
        self.push(result);
        Ok(())
    }

    fn unary(&mut self, method: &str, apply: fn(f64) -> f64) -> Result<()> {
        let operand = self.pop();
        if self.begin_operator(&operand, method, &[])? {
            return Ok(());
        }
        let Value::Number(n) = operand else {
            return Err(self.error("TypeError", "Operand must be a number."));
        };
        self.push(Value::Number(apply(n)));
        Ok(())
    }

    fn push_variable(&mut self, value: Value) -> Result<()> {
        match value {
            Value::Callable(function) if function.is_property() => {
                self.begin_callable(&function, Vec::new())
            }
            Value::Undefined => {
                let name = self.current_token();
                self.push_global(&name)
            }
            value => {
                self.push(value);
                Ok(())
            }
        }
    }

    fn push_global(&mut self, name: &Token) -> Result<()> {
        let value = self.frame.globals.borrow().get(&name.lexeme);
        match value {
            Some(value) => self.push_variable(value),
            None => Err(self.undefined_variable(name)),
        }
    }

    fn set_global(&mut self, name: &Token) -> Result<()> {
        let value = self.peek().clone();
        if self.frame.globals.borrow_mut().assign(&name.lexeme, value) {
            Ok(())
        } else {
            Err(self.undefined_variable(name))
        }
    }

    fn start_iteration(&mut self, slot: u32, comprehension: bool) -> Result<()> {
        let state = match self.pop() {
            Value::List(list) => Value::list(list.borrow().clone()),
            Value::Dict(dict) => {
                let keys = dict.borrow().keys().cloned().map(Value::String).collect();
                Value::list(keys)
            }
            value if find_operator(&value, "__next__").is_some() => value,
            value => {
                let message = match (comprehension, value) {
                    (false, _) => "Only lists, dictionaries, and custom iterators are iterable.",
                    (true, Value::Instance(_)) => "Object is not iterable in list comprehension.",
                    _ => "Only lists, dicts, and iterators are iterable in list comprehensions.",
                };
                return Err(self.error("TypeError", message));
            }
        };
        *self.local(slot) = state;
        *self.local(slot + 1) = Value::Number(0.0);
        Ok(())
    }

    fn next_element(&mut self, slot: u32) -> Result<Option<Value>> {
        let index = match self.local(slot + 1) {
            Value::Number(n) => {
                *n += 1.0;
                *n as usize - 1
            }
            _ => unreachable!("the iteration state is a number"),
        };
        if let Value::List(list) = self.local(slot) {
            return Ok(list.borrow().get(index).cloned());
        }
        let iterator = self.local(slot).clone();
        let Some(method) = find_operator(&iterator, "__next__") else {
            unreachable!("checked when the iteration started")
        };
        match self.call_function(&method, Vec::new())? {
            Value::Nil => Ok(None),
            element => Ok(Some(element)),
        }
    }

    fn closure(&mut self, proto: &Rc<Proto>) -> KyroFunction {
        let upvalues = proto
            .upvalues
            .iter()
            .map(|source| {
                if source.is_local {
                    self.capture(self.frame.base + source.index as usize)
                } else {
                    self.frame.upvalues[source.index as usize].clone()
                }
            })
            .collect();

        let mut defaults = Vec::new();
        for default in proto.computed_defaults() {
            defaults.push(self.closure(default));
        }
        KyroFunction::new(
            proto.clone(),
            upvalues,
            defaults.into(),
            self.frame.globals.clone(),
        )
    }

    fn decorate(&mut self, method: bool) -> Result<()> {
        let decorator = self.pop();
        let function = self.pop();
        let Value::Callable(decorator) = decorator else {
            self.push(function);
            return Ok(());
        };
        let result = decorator.call(self, vec![function.clone()])?;
        self.push(match result {
            Value::Callable(_) => result,
            _ if method => function,
            _ => result,
        });
        Ok(())
    }

    fn superclasses(&mut self, index: u32, slot: u32) -> Result<()> {
        let proto = self.frame.proto.clone();
        let spec = &proto.classes[index as usize];
        let mut superclasses = self.pop_many(spec.superclasses.len());

        for (value, token) in superclasses.iter().zip(&spec.superclasses) {
            if !matches!(value, Value::Class(_)) {
                return Err(self.raise_error(
                    "TypeError",
                    "Superclass must be a class.",
                    token.clone(),
                ));
            }
        }
        if superclasses.is_empty() && spec.name != "Object" {
            let object = self.frame.globals.borrow().get("Object");
            superclasses.extend(object.filter(|value| matches!(value, Value::Class(_))));
        }

        *self.local(slot) = superclasses.first().cloned().unwrap_or(Value::Nil);
        self.push(Value::list(superclasses));
        Ok(())
    }

    fn class(&mut self, index: u32) {
        let proto = self.frame.proto.clone();
        let spec = &proto.classes[index as usize];

        let methods = self.pop_many(spec.methods.len());
        let methods = spec.methods.iter().cloned().zip(methods);
        let methods = methods.filter_map(|(name, method)| match method {
            Value::Callable(method) => Some((name, method.as_function()?.clone())),
            _ => None,
        });
        let methods = methods.collect();

        let variables = self.pop_many(spec.variables.len());
        let variables = spec.variables.iter().cloned().zip(variables).collect();

        let superclasses = match self.pop() {
            Value::List(list) => list
                .borrow()
                .iter()
                .filter_map(|value| match value {
                    Value::Class(class) => Some(class.clone()),
                    _ => None,
                })
                .collect(),
            _ => unreachable!("superclasses are in a list"),
        };

        self.push(Value::Class(Rc::new(KyroClass {
            name: spec.name.clone(),
            superclasses,
            methods,
            class_variables: RefCell::new(variables),
            doc: spec.doc.clone(),
        })));
    }

    fn unpack(&mut self, values: usize, targets: usize) -> Result<()> {
        let mut values = self.pop_many(values);
        if let ([Value::List(list)], true) = (values.as_slice(), targets > 1) {
            let elements = list.borrow().clone();
            values = elements;
        }
        if targets > values.len() {
            return Err(self.error(
                "ValueError",
                &format!(
                    "Not enough values to unpack (expected {targets}, got {}).",
                    values.len()
                ),
            ));
        }
        self.push(Value::list(values));
        Ok(())
    }

    pub(super) fn run(&mut self, depth: usize) -> Result<Value> {
        loop {
            if self.frames.len() == depth {
                return Ok(self.pop());
            }
            match self.execute(depth) {
                Ok(value) => return Ok(value),
                Err(error) => self.unwind(error, depth)?,
            }
        }
    }

    pub(super) fn unwind(&mut self, mut error: RuntimeError, depth: usize) -> Result<()> {
        let handler = self.handlers.pop_if(|handler| handler.frames > depth);
        let target_depth = handler.as_ref().map_or(depth, |handler| handler.frames);

        while self.frames.len() > target_depth {
            if handler.is_none() {
                let token = if error.trace.is_empty() {
                    error.token.clone()
                } else {
                    self.current_token()
                };
                error.trace.push(TraceEntry {
                    function: self.frame.proto.name.clone(),
                    token,
                });
            }
            self.leave();
        }
        let Some(handler) = handler else {
            return Err(error);
        };
        self.close_upvalues(handler.first_local);
        let locals_end = self.frame.base + self.frame.proto.slots as usize;
        self.stack[handler.first_local..locals_end].fill(Value::Undefined);
        self.stack.truncate(handler.stack);
        self.push(error.value);
        self.frame.ip = handler.target;
        Ok(())
    }

    fn leave(&mut self) -> Frame {
        while self
            .handlers
            .pop_if(|handler| handler.frames >= self.frames.len())
            .is_some()
        {}
        self.close_upvalues(self.frame.base);
        self.stack.truncate(self.frame.floor);
        let caller = self.frames.pop().expect("a calling frame");
        std::mem::replace(&mut self.frame, caller)
    }

    fn execute(&mut self, depth: usize) -> Result<Value> {
        loop {
            let op = self.frame.proto.code[self.frame.ip];
            self.frame.ip += 1;

            match op {
                Op::Const(index) => {
                    let value = self.frame.proto.constants[index as usize].clone();
                    self.push(value);
                }
                Op::Nil => self.push(Value::Nil),
                Op::True => self.push(Value::Bool(true)),
                Op::False => self.push(Value::Bool(false)),
                Op::Pop => {
                    self.pop();
                }
                Op::Dup => self.push(self.peek().clone()),

                Op::GetLocal(slot) => {
                    let value = self.local(slot).clone();
                    self.push_variable(value)?;
                }
                Op::SetLocal(slot) => *self.local(slot) = self.peek().clone(),
                Op::SetImplicit(slot) => {
                    if let Value::Undefined = self.local(slot) {
                        let name = self.current_token();
                        self.set_global(&name)?;
                    } else {
                        *self.local(slot) = self.peek().clone();
                    }
                }
                Op::DefineLocal(slot) => *self.local(slot) = self.pop(),
                Op::Undefine(slot) => *self.local(slot) = Value::Undefined,
                Op::GetUpvalue(index) => {
                    let value = match &*self.frame.upvalues[index as usize].borrow() {
                        Upvalue::Open(index) => self.stack[*index].clone(),
                        Upvalue::Closed(value) => value.clone(),
                    };
                    self.push_variable(value)?;
                }
                Op::SetUpvalue(index) => {
                    let value = self.peek().clone();
                    let upvalue = self.frame.upvalues[index as usize].clone();
                    let mut upvalue = upvalue.borrow_mut();
                    let variable = match &mut *upvalue {
                        Upvalue::Open(index) => &mut self.stack[*index],
                        Upvalue::Closed(value) => value,
                    };
                    if let Value::Undefined = variable {
                        drop(upvalue);
                        let name = self.current_token();
                        self.set_global(&name)?;
                    } else {
                        *variable = value;
                    }
                }
                Op::CloseUpvalues(slot) => self.close_upvalues(self.frame.base + slot as usize),
                Op::ClearLocals { from, to } => {
                    let base = self.frame.base;
                    self.stack[base + from as usize..base + to as usize].fill(Value::Undefined);
                }
                Op::GetGlobal { token } => {
                    let proto = self.frame.proto.clone();
                    self.push_global(&proto.tokens[token as usize])?;
                }
                Op::SetGlobal { token } => {
                    let proto = self.frame.proto.clone();
                    self.set_global(&proto.tokens[token as usize])?;
                }
                Op::DefineGlobal { token } => {
                    let value = self.pop();
                    let name = self.frame.proto.tokens[token as usize].lexeme.clone();
                    self.frame.globals.borrow_mut().define(name, value);
                }
                Op::AssignGlobal { token } => {
                    let value = self.pop();
                    let name = self.frame.proto.tokens[token as usize].lexeme.clone();
                    let mut globals = self.frame.globals.borrow_mut();
                    if !globals.assign(&name, value.clone()) {
                        globals.define(name, value);
                    }
                }
                Op::AssignImplicit(slot) => {
                    let value = self.pop();
                    let is_defined = !matches!(self.local(slot), Value::Undefined);
                    let name = self.current_token().lexeme;
                    if is_defined || !self.frame.globals.borrow_mut().assign(&name, value.clone()) {
                        *self.local(slot) = value;
                    }
                }

                Op::Binary(op) => {
                    if let [.., Value::Number(a), Value::Number(b)] = self.stack.as_slice() {
                        if op != BinaryOp::Mod || *b != 0.0 {
                            let result = number_op(op, *a, *b);
                            self.stack.pop();
                            *self.stack.last_mut().expect("the left operand") = result;
                            continue;
                        }
                    }
                    self.binary(op)?;
                }
                Op::Negate => self.unary("__neg__", |n| -n)?,
                Op::Invert => self.unary("__invert__", |n| !(n as i64) as f64)?,
                Op::Not => {
                    let value = self.pop();
                    self.push(Value::Bool(!is_truthy(&value)));
                }

                Op::Jump(target) => self.frame.ip = target as usize,
                Op::JumpIfFalse(target) => {
                    if !is_truthy(&self.pop()) {
                        self.frame.ip = target as usize;
                    }
                }
                Op::JumpIfFalsePeek(target) => {
                    if !is_truthy(self.peek()) {
                        self.frame.ip = target as usize;
                    }
                }
                Op::JumpIfTruePeek(target) => {
                    if is_truthy(self.peek()) {
                        self.frame.ip = target as usize;
                    }
                }

                Op::Call(count) => self.call_value(count as usize, None, None)?,
                Op::CallKeyword(index) => {
                    let names = self.frame.proto.keyword_calls[index as usize].clone();
                    self.call_value(names.len(), Some(&names), None)?;
                }
                Op::CallMethod(index) => self.call_method(index)?,
                Op::Return => {
                    let result = self.pop();
                    let finished = self.leave();
                    let result = finished.instance.unwrap_or(result);
                    if self.frames.len() == depth {
                        return Ok(result);
                    }
                    self.push(result);
                }

                Op::Await => {
                    let Value::Task(task) = self.pop() else {
                        let message = "Can only await tasks, such as calls of async functions.";
                        return Err(self.error("TypeError", message));
                    };
                    let value = match task.result() {
                        Some(result) => result?,
                        None if self.frame.proto.is_async => {
                            self.awaiting = Some(task);
                            return Ok(Value::Nil);
                        }
                        None => self.block_on(&task)?,
                    };
                    self.push(value);
                }

                Op::GetAttr { token } => {
                    let proto = self.frame.proto.clone();
                    let object = self.pop();
                    let value = self.attribute(object, &proto.tokens[token as usize])?;
                    self.push(value);
                }
                Op::SetAttr { token } => {
                    let proto = self.frame.proto.clone();
                    let value = self.pop();
                    let object = self.pop();
                    let value = self.set_attribute(object, &proto.tokens[token as usize], value)?;
                    self.push(value);
                }
                Op::StoreAttr { token } => {
                    let proto = self.frame.proto.clone();
                    let object = self.pop();
                    let value = self.pop();
                    if let Value::Instance(instance) = object {
                        let name = &proto.tokens[token as usize].lexeme;
                        self.set_raw_attribute(instance, name, value)?;
                    }
                }
                Op::GetSuper { token } => {
                    let proto = self.frame.proto.clone();
                    let method = self.super_method(&proto.tokens[token as usize])?;
                    self.push(method);
                }
                Op::GetIndex => self.get_index()?,
                Op::SetIndex => {
                    let value = self.pop();
                    let index = self.pop();
                    let object = self.pop();
                    self.set_index(object, index, value.clone())?;
                    self.push(value);
                }
                Op::StoreIndex => {
                    let index = self.pop();
                    let object = self.pop();
                    let value = self.pop();
                    self.set_index(object, index, value)?;
                }

                Op::List(count) => {
                    let elements = self.pop_many(count as usize);
                    self.push(Value::list(elements));
                }
                Op::Dict(count) => {
                    let mut entries = self.pop_many(count as usize * 2).into_iter();
                    let mut dict = Map::with_capacity(count as usize);
                    while let (Some(key), Some(value)) = (entries.next(), entries.next()) {
                        dict.insert(dict_key(key), value);
                    }
                    self.push(Value::dict(dict));
                }
                Op::Slice { start, end, step } => {
                    let step = self.slice_part(step, "step");
                    let end = self.slice_part(end, "end");
                    let start = self.slice_part(start, "start");
                    self.push(Value::Slice(Box::new(Slice {
                        start: start?,
                        end: end?,
                        step: step?,
                    })));
                }
                Op::Interpolate(count) => {
                    let mut result = String::new();
                    for part in self.pop_many(count as usize) {
                        result.push_str(&self.stringify(&part));
                    }
                    self.push(Value::String(result));
                }
                Op::Echo => {
                    let value = self.pop();
                    println!("{}", self.stringify(&value));
                }

                Op::IterStart {
                    slot,
                    comprehension,
                } => self.start_iteration(slot, comprehension)?,
                Op::IterNext { slot, exit } => match self.next_element(slot)? {
                    Some(element) => self.push(element),
                    None => self.frame.ip = exit as usize,
                },
                Op::Append(slot) => {
                    let value = self.pop();
                    if let Value::List(list) = self.local(slot) {
                        list.borrow_mut().push(value);
                    }
                }

                Op::DestructureList(index) => {
                    let Value::List(list) = self.pop() else {
                        let message = "Right-hand side of list destructuring must be a list.";
                        return Err(self.error("TypeError", message));
                    };
                    let count = self.frame.proto.destructures[index as usize].len();
                    let elements = list.borrow().clone();
                    let elements = elements.into_iter().chain(std::iter::repeat(Value::Nil));
                    self.stack.extend(elements.take(count));
                }
                Op::DestructureDict(index) => {
                    let Value::Dict(dict) = self.pop() else {
                        let message =
                            "Right-hand side of dictionary destructuring must be a dictionary.";
                        return Err(self.error("TypeError", message));
                    };
                    for name in &self.frame.proto.destructures[index as usize] {
                        let value = dict.borrow().get(name).cloned();
                        self.stack.push(value.unwrap_or(Value::Nil));
                    }
                }
                Op::Unpack { values, targets } => {
                    self.unpack(values as usize, targets as usize)?;
                }
                Op::UnpackItem(index) => {
                    let Value::List(list) = self.peek() else {
                        unreachable!("unpacked values are in a list")
                    };
                    let value = list.borrow()[index as usize].clone();
                    self.push(value);
                }

                Op::Closure(index) => {
                    let proto = self.frame.proto.protos[index as usize].clone();
                    let function = self.closure(&proto);
                    self.push(Value::Callable(Rc::new(function)));
                }
                Op::Decorate { method } => self.decorate(method)?,
                Op::BindDecorated => {
                    let (Value::Callable(delegate), Value::Callable(method)) =
                        (self.pop(), self.pop())
                    else {
                        unreachable!("decorating a method results in a callable")
                    };
                    let mut method = method.as_function().expect("a Kyro function").clone();
                    method.decorated_delegate = Some(delegate);
                    self.push(Value::Callable(Rc::new(method)));
                }
                Op::Superclasses { class, slot } => self.superclasses(class, slot)?,
                Op::Class(index) => self.class(index),

                Op::PushHandler { target, slot } => self.handlers.push(Handler {
                    frames: self.frames.len(),
                    stack: self.stack.len(),
                    target: target as usize,
                    first_local: self.frame.base + slot as usize,
                }),
                Op::PopHandler => {
                    self.handlers.pop();
                }
                Op::Throw => {
                    let value = self.pop();
                    let token = self.current_token();
                    return Err(RuntimeError::new(token, value));
                }
            }
        }
    }

    fn slice_part(&mut self, is_given: bool, name: &str) -> Result<Option<f64>> {
        if !is_given {
            return Ok(None);
        }
        match self.pop() {
            Value::Number(n) => Ok(Some(n)),
            _ => Err(self.error("TypeError", &format!("Slice {name} must be a number."))),
        }
    }
}

fn doc_value(doc: Option<&str>) -> Value {
    doc.map_or(Value::Nil, |doc| Value::String(doc.to_string()))
}

fn dict_key(value: Value) -> String {
    match value {
        Value::String(s) => s,
        other => other.to_string(),
    }
}

pub fn find_operator(value: &Value, method: &str) -> Option<KyroFunction> {
    let Value::Instance(instance) = value else {
        return None;
    };
    let method = instance.borrow().class.find_method(method)?;
    Some(method.bind(instance.clone()))
}

pub fn operator_method(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "__add__",
        BinaryOp::Sub => "__sub__",
        BinaryOp::Mul => "__mul__",
        BinaryOp::Div => "__div__",
        BinaryOp::Mod => "__mod__",
        BinaryOp::BitAnd => "__and__",
        BinaryOp::BitOr => "__or__",
        BinaryOp::BitXor => "__xor__",
        BinaryOp::Shl => "__lshift__",
        BinaryOp::Shr => "__rshift__",
        BinaryOp::Greater => "__gt__",
        BinaryOp::GreaterEqual => "__ge__",
        BinaryOp::Less => "__lt__",
        BinaryOp::LessEqual => "__le__",
        BinaryOp::Equal => "__eq__",
        BinaryOp::NotEqual => "__ne__",
    }
}

fn number_op(op: BinaryOp, a: f64, b: f64) -> Value {
    let int = |f: fn(i64, i64) -> i64| Value::Number(f(a as i64, b as i64) as f64);
    match op {
        BinaryOp::Add => Value::Number(a + b),
        BinaryOp::Sub => Value::Number(a - b),
        BinaryOp::Mul => Value::Number(a * b),
        BinaryOp::Div => Value::Number(a / b),
        BinaryOp::Mod => Value::Number(a % b),
        BinaryOp::BitAnd => int(|a, b| a & b),
        BinaryOp::BitOr => int(|a, b| a | b),
        BinaryOp::BitXor => int(|a, b| a ^ b),
        BinaryOp::Shl => int(|a, b| a.wrapping_shl(b as u32)),
        BinaryOp::Shr => int(|a, b| a.wrapping_shr(b as u32)),
        BinaryOp::Greater => Value::Bool(a > b),
        BinaryOp::GreaterEqual => Value::Bool(a >= b),
        BinaryOp::Less => Value::Bool(a < b),
        BinaryOp::LessEqual => Value::Bool(a <= b),
        BinaryOp::Equal => Value::Bool(a == b),
        BinaryOp::NotEqual => Value::Bool(a != b),
    }
}

pub fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Nil => false,
        Value::Bool(b) => *b,
        _ => true,
    }
}

pub fn is_equal(left: &Value, right: &Value) -> bool {
    is_equal_inside(left, right, &mut HashSet::new())
}

fn is_equal_inside(
    left: &Value,
    right: &Value,
    compared: &mut HashSet<(*const (), *const ())>,
) -> bool {
    match (left, right) {
        (Value::Nil, Value::Nil) => true,
        (Value::Nil, _) => false,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Number(a), Value::Number(b)) => a == b,
        (Value::String(a), Value::String(b)) => a == b,
        (Value::Class(a), Value::Class(b)) => Rc::ptr_eq(a, b) || a.name == b.name,
        (Value::Callable(a), Value::Callable(b)) => Rc::ptr_eq(a, b),
        (Value::Instance(a), Value::Instance(b)) => Rc::ptr_eq(a, b),
        (Value::Task(a), Value::Task(b)) => Rc::ptr_eq(a, b),
        (Value::List(a), Value::List(b)) => {
            if !compared.insert((Rc::as_ptr(a).cast(), Rc::as_ptr(b).cast())) {
                return true;
            }
            let a_borrow = a.borrow();
            let b_borrow = b.borrow();
            if a_borrow.len() != b_borrow.len() {
                return false;
            }
            for i in 0..a_borrow.len() {
                if !is_equal_inside(&a_borrow[i], &b_borrow[i], compared) {
                    return false;
                }
            }
            true
        }
        (Value::Dict(a), Value::Dict(b)) => {
            if !compared.insert((Rc::as_ptr(a).cast(), Rc::as_ptr(b).cast())) {
                return true;
            }
            let a_borrow = a.borrow();
            let b_borrow = b.borrow();
            if a_borrow.len() != b_borrow.len() {
                return false;
            }
            for (k, v) in a_borrow.iter() {
                if let Some(b_v) = b_borrow.get(k) {
                    if !is_equal_inside(v, b_v, compared) {
                        return false;
                    }
                } else {
                    return false;
                }
            }
            true
        }
        _ => false,
    }
}
