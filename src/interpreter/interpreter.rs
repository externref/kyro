use crate::{
    interpreter::{
        callable::KyroCallable, class::KyroClass, environment::EnvRef, environment::Environment,
        function::KyroFunction, instance::KyroInstance, runtime_error::RuntimeError, value::Value,
    },
    parser::{
        expr::{Argument, Expr, ExprVisitor},
        stmt::{Parameter, Stmt},
        tokens::{Literal, Token, TokenType},
    },
    primitives,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub struct Interpreter {
    pub environment: EnvRef,
    pub locals: HashMap<usize, usize>,
    pub next_id: usize,
    pub modules: HashMap<String, Value>,
    pub current_token: Token,
}

static VERSION: &str = include_str!("../.version");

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

        Self {
            environment: Rc::new(RefCell::new(env)),
            locals: HashMap::new(),
            next_id: 0,
            modules: HashMap::new(),
            current_token: Token::new(TokenType::Eof, "".to_string(), None, 1),
        }
    }

    pub fn try_call_binary_op(
        &mut self,
        left: &Value,
        method_name: &str, // dunder methods like __add__, __mul__, __div__ etc are between two classes, method is called on left, right is the "other"
        right: &Value,
    ) -> Option<Result<Value, RuntimeError>> {
        if let Value::Instance(instance) = left {
            let method_opt = instance.borrow().class.find_method(method_name);
            if let Some(method) = method_opt {
                let bound = method.bind(instance.clone());
                return Some(bound.call(self, vec![right.clone()]));
            }
        }
        None
    }

    pub fn get_raw_attribute(
        &mut self,
        instance: Rc<RefCell<KyroInstance>>,
        name: &str,
    ) -> Result<Value, RuntimeError> {
        if name == "__class__" {
            let cls = instance.borrow().class.clone();
            return Ok(Value::Class(cls));
        }

        if name == "__doc__" {
            let doc_val = instance
                .borrow()
                .class
                .doc
                .as_ref()
                .map_or(Value::Nil, |doc_str| Value::String(doc_str.clone()));
            return Ok(doc_val);
        }

        let field_val = instance.borrow().fields.get(name).cloned();
        if let Some(value) = field_val {
            if let Value::Callable(ref func) = value {
                if func.is_property() {
                    return func.call(self, Vec::new());
                }
            }
            return Ok(value);
        }

        let method_opt = instance.borrow().class.find_method(name);
        if let Some(method) = method_opt {
            let bound_method = method.bind(instance.clone());
            if bound_method.is_property() {
                return bound_method.call(self, Vec::new());
            }
            return Ok(Value::Callable(Rc::new(bound_method)));
        }

        let class_var_opt = instance
            .borrow()
            .class
            .class_variables
            .borrow()
            .get(name)
            .cloned();
        if let Some(val) = class_var_opt {
            return Ok(val);
        }

        Err(self.raise_error(
            "AttributeError",
            &format!("Undefined property '{}'.", name),
            Token::new(
                TokenType::Identifier,
                name.to_string(),
                None,
                self.current_token.line,
            ),
        ))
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
        let err_class = self.environment.borrow().get(class_name);
        let value = if let Some(Value::Class(class)) = err_class {
            let instance = Rc::new(RefCell::new(KyroInstance {
                class: class.clone(),
                fields: {
                    let mut f = HashMap::new();
                    f.insert("message".to_string(), Value::String(message.to_string()));
                    f
                },
            }));
            Value::Instance(instance)
        } else {
            Value::String(format!("{class_name}: {message}"))
        };

        RuntimeError::Error { token, value }
    }

    pub fn resolve(&mut self, id: usize, depth: usize) {
        self.locals.insert(id, depth);
    }

    pub fn interpret(&mut self, expr: &Expr) -> Result<Value, RuntimeError> {
        expr.accept(self)
    }

    pub fn execute(&mut self, stmt: &Stmt) -> Result<(), RuntimeError> {
        match stmt {
            Stmt::Expression(expr) => {
                self.interpret(expr)?;
            }
            Stmt::Echo(expr) => {
                let value = self.interpret(expr)?;
                let str_val = self.stringify(&value);
                println!("{}", str_val);
            }
            Stmt::Var { name, initializer } => {
                self.current_token = name.clone();
                let value = match initializer {
                    Some(expr) => self.interpret(expr)?,
                    None => Value::Nil,
                };

                self.environment
                    .borrow_mut()
                    .define(name.lexeme.clone(), value);
            }

            Stmt::VarDestructure {
                names,
                is_dict,
                initializer,
            } => {
                let init_val = self.interpret(initializer)?;
                if *is_dict {
                    let dict = match init_val {
                        Value::Dict(d) => d,
                        _ => {
                            return Err(self.raise_error(
                                "TypeError",
                                "Right-hand side of dictionary destructuring must be a dictionary.",
                                Token::new(
                                    TokenType::Identifier,
                                    "destructure".to_string(),
                                    None,
                                    0,
                                ),
                            ));
                        }
                    };
                    for name in names {
                        let val = dict
                            .borrow()
                            .get(&name.lexeme)
                            .cloned()
                            .unwrap_or(Value::Nil);
                        self.environment
                            .borrow_mut()
                            .define(name.lexeme.clone(), val);
                    }
                } else {
                    let list = match init_val {
                        Value::List(l) => l,
                        _ => {
                            return Err(self.raise_error(
                                "TypeError",
                                "Right-hand side of list destructuring must be a list.",
                                Token::new(
                                    TokenType::Identifier,
                                    "destructure".to_string(),
                                    None,
                                    0,
                                ),
                            ));
                        }
                    };
                    for (i, name) in names.iter().enumerate() {
                        let val = list.borrow().get(i).cloned().unwrap_or(Value::Nil);
                        self.environment
                            .borrow_mut()
                            .define(name.lexeme.clone(), val);
                    }
                }
            }

            Stmt::Block(statements) => {
                let environment = Rc::new(RefCell::new(Environment::from_enclosing(
                    self.environment.clone(),
                )));

                self.execute_block(statements, environment)?;
            }
            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => {
                let value = self.interpret(condition)?;

                if is_truthy(&value) {
                    self.execute(then_branch)?;
                } else if let Some(branch) = else_branch {
                    self.execute(branch)?;
                }
            }
            Stmt::While { condition, body } => {
                while is_truthy(&self.interpret(condition)?) {
                    match self.execute(body) {
                        Ok(_) => {}
                        Err(RuntimeError::Break) => break,
                        Err(RuntimeError::Continue) => continue,
                        Err(e) => return Err(e),
                    }
                }
            }
            Stmt::For {
                initializer,
                condition,
                increment,
                body,
            } => {
                let previous_env = self.environment.clone();
                let loop_env = Rc::new(RefCell::new(Environment::from_enclosing(
                    self.environment.clone(),
                )));
                self.environment = loop_env;

                let mut run_loop = || -> Result<(), RuntimeError> {
                    if let Some(init) = initializer {
                        self.execute(init)?;
                    }
                    while is_truthy(&self.interpret(condition)?) {
                        match self.execute(body) {
                            Ok(_) => {}
                            Err(RuntimeError::Break) => break,
                            Err(RuntimeError::Continue) => {}
                            Err(e) => return Err(e),
                        }
                        if let Some(inc) = increment {
                            self.interpret(inc)?;
                        }
                    }
                    Ok(())
                };

                let result = run_loop();
                self.environment = previous_env;
                result?;
            }
            Stmt::ForIn {
                var_name,
                collection,
                body,
            } => {
                let col_val = self.interpret(collection)?;
                match col_val {
                    Value::List(list) => {
                        let elements = list.borrow().clone();
                        for elem in elements {
                            let loop_env = Rc::new(RefCell::new(Environment::from_enclosing(
                                self.environment.clone(),
                            )));
                            loop_env.borrow_mut().define(var_name.lexeme.clone(), elem);
                            let previous_env = std::mem::replace(&mut self.environment, loop_env);

                            let result = self.execute(body);
                            self.environment = previous_env;

                            match result {
                                Ok(_) => {}
                                Err(RuntimeError::Break) => break,
                                Err(RuntimeError::Continue) => {}
                                Err(e) => return Err(e),
                            }
                        }
                    }
                    Value::Dict(dict) => {
                        let keys: Vec<String> = dict.borrow().keys().cloned().collect();
                        for key in keys {
                            let elem = Value::String(key);
                            let loop_env = Rc::new(RefCell::new(Environment::from_enclosing(
                                self.environment.clone(),
                            )));
                            loop_env.borrow_mut().define(var_name.lexeme.clone(), elem);
                            let previous_env = std::mem::replace(&mut self.environment, loop_env);

                            let result = self.execute(body);
                            self.environment = previous_env;

                            match result {
                                Ok(_) => {}
                                Err(RuntimeError::Break) => break,
                                Err(RuntimeError::Continue) => {}
                                Err(e) => return Err(e),
                            }
                        }
                    }
                    Value::Instance(instance) => {
                        let next_method_opt = instance.borrow().class.find_method("__next__");

                        if let Some(next_method) = next_method_opt {
                            loop {
                                let bound = next_method.bind(instance.clone());
                                let elem = bound.call(self, Vec::new())?;
                                if let Value::Nil = elem {
                                    break;
                                }

                                let loop_env = Rc::new(RefCell::new(Environment::from_enclosing(
                                    self.environment.clone(),
                                )));
                                loop_env.borrow_mut().define(var_name.lexeme.clone(), elem);
                                let previous_env =
                                    std::mem::replace(&mut self.environment, loop_env);

                                let result = self.execute(body);
                                self.environment = previous_env;

                                match result {
                                    Ok(_) => {}
                                    Err(RuntimeError::Break) => break,
                                    Err(RuntimeError::Continue) => {}
                                    Err(e) => return Err(e),
                                }
                            }
                        } else {
                            return Err(self.raise_error(
                                "TypeError",
                                "Only lists, dictionaries, and custom iterators are iterable.",
                                var_name.clone(),
                            ));
                        }
                    }
                    _ => {
                        return Err(self.raise_error(
                            "TypeError",
                            "Only lists, dictionaries, and custom iterators are iterable.",
                            var_name.clone(),
                        ));
                    }
                }
            }
            Stmt::Break { keyword: _ } => {
                return Err(RuntimeError::Break);
            }
            Stmt::Continue { keyword: _ } => {
                return Err(RuntimeError::Continue);
            }
            Stmt::Function {
                name,
                doc,
                decorators,
                ..
            } => {
                let base_func =
                    KyroFunction::new(stmt.clone(), self.environment.clone(), false, doc.clone());
                let mut current_callable: Value = Value::Callable(Rc::new(base_func));

                for dec_expr in decorators {
                    let dec_val = self.interpret(dec_expr)?;
                    if let Value::Callable(dec_func) = dec_val {
                        current_callable = dec_func.call(self, vec![current_callable])?;
                    }
                }

                self.environment
                    .borrow_mut()
                    .define(name.lexeme.clone(), current_callable);
            }
            Stmt::Return { value, .. } => {
                let val = if let Some(expr) = value {
                    self.interpret(expr)?
                } else {
                    Value::Nil
                };

                return Err(RuntimeError::Return(val));
            }
            Stmt::Class {
                name,
                super_classes,
                methods,
                class_variables,
                doc,
            } => {
                let mut superclasses_val = Vec::new();
                for super_expr in super_classes {
                    let val = self.interpret(super_expr)?;
                    if let Value::Class(cls) = val {
                        superclasses_val.push(cls);
                    } else {
                        return Err(self.raise_error(
                            "TypeError",
                            "Superclass must be a class.",
                            match super_expr {
                                Expr::Variable { name, .. } => name.clone(),
                                _ => name.clone(),
                            },
                        ));
                    }
                }

                if superclasses_val.is_empty() && name.lexeme != "Object" {
                    if let Some(Value::Class(obj_cls)) = self.environment.borrow().get("Object") {
                        superclasses_val.push(obj_cls);
                    }
                }

                self.environment
                    .borrow_mut()
                    .define(name.lexeme.clone(), Value::Nil);

                let previous_env = self.environment.clone();
                if !superclasses_val.is_empty() {
                    let mut super_env = Environment::from_enclosing(self.environment.clone());
                    super_env.define(
                        "super".to_string(),
                        Value::Class(superclasses_val[0].clone()),
                    );
                    self.environment = Rc::new(RefCell::new(super_env));
                }

                let mut class_vars = HashMap::new();
                for var_stmt in class_variables {
                    if let Stmt::Var {
                        name: v_name,
                        initializer,
                    } = var_stmt
                    {
                        let val = match initializer {
                            Some(init_expr) => self.interpret(init_expr)?,
                            None => Value::Nil,
                        };
                        class_vars.insert(v_name.lexeme.clone(), val);
                    }
                }

                let mut method_map = std::collections::HashMap::new();

                for method_stmt in methods {
                    if let Stmt::Function {
                        name: mname,
                        doc: mdoc,
                        decorators,
                        ..
                    } = &method_stmt
                    {
                        let is_initializer = mname.lexeme == "__init__";
                        let mut base_func = KyroFunction::new(
                            method_stmt.clone(),
                            self.environment.clone(),
                            is_initializer,
                            mdoc.clone(),
                        );

                        if decorators.is_empty() {
                            method_map.insert(mname.lexeme.clone(), base_func);
                        } else {
                            let mut current_callable: Rc<dyn KyroCallable> =
                                Rc::new(base_func.clone());

                            for dec_expr in decorators {
                                let dec_val = self.interpret(dec_expr)?;
                                if let Value::Callable(dec_func) = dec_val {
                                    let result = dec_func.call(
                                        self,
                                        vec![Value::Callable(current_callable.clone())],
                                    )?;
                                    if let Value::Callable(res_callable) = result {
                                        current_callable = res_callable;
                                    }
                                }
                            }

                            base_func.decorated_delegate = Some(current_callable);
                            method_map.insert(mname.lexeme.clone(), base_func);
                        }
                    }
                }

                let class = KyroClass {
                    name: name.lexeme.clone(),
                    superclasses: superclasses_val.clone(),
                    methods: method_map,
                    class_variables: RefCell::new(class_vars),
                    doc: doc.clone(),
                };

                let class_val = Value::Class(Rc::new(class));

                if !superclasses_val.is_empty() {
                    self.environment = previous_env;
                }

                self.environment
                    .borrow_mut()
                    .assign(&name.lexeme, class_val);
            }
            Stmt::TryCatch {
                try_branch,
                exception_var,
                catch_branch,
            } => match self.execute(try_branch) {
                Ok(_) => {}

                Err(RuntimeError::Return(v)) => {
                    return Err(RuntimeError::Return(v));
                }

                Err(RuntimeError::Error { token: _, value }) => {
                    let catch_env = Rc::new(RefCell::new(Environment::from_enclosing(
                        self.environment.clone(),
                    )));
                    catch_env
                        .borrow_mut()
                        .define(exception_var.lexeme.clone(), value);

                    let previous_env = std::mem::replace(&mut self.environment, catch_env);
                    let result = self.execute(catch_branch);
                    self.environment = previous_env;
                    result?;
                }
                Err(RuntimeError::Break) => return Err(RuntimeError::Break),
                Err(RuntimeError::Continue) => return Err(RuntimeError::Continue),
            },
            Stmt::Throw { keyword, value } => {
                let err_val = self.interpret(value)?;
                return Err(RuntimeError::Error {
                    token: keyword.clone(),
                    value: err_val,
                });
            }
        }
        Ok(())
    }

    pub fn execute_block(
        &mut self,
        statements: &[Stmt],
        environment: EnvRef,
    ) -> Result<(), RuntimeError> {
        let previous = std::mem::replace(&mut self.environment, environment);

        for stmt in statements {
            match self.execute(stmt) {
                Ok(_) => {}

                Err(RuntimeError::Return(v)) => {
                    self.environment = previous;
                    return Err(RuntimeError::Return(v));
                }

                Err(e) => {
                    self.environment = previous;
                    return Err(e);
                }
            }
        }

        self.environment = previous;

        Ok(())
    }

    fn look_up_variable(&self, name: &Token, id: usize) -> Result<Value, RuntimeError> {
        if let Some(distance) = self.locals.get(&id) {
            Environment::get_at(self.environment.clone(), *distance, &name.lexeme).ok_or_else(
                || {
                    self.raise_error(
                        "ValueError",
                        &format!("Undefined variable '{}'.", name.lexeme),
                        name.clone(),
                    )
                },
            )
        } else {
            self.environment.borrow().get(&name.lexeme).ok_or_else(|| {
                self.raise_error(
                    "ValueError",
                    &format!("Undefined variable '{}'.", name.lexeme),
                    name.clone(),
                )
            })
        }
    }

    fn resolve_callable_arguments(
        &mut self,
        func: &Rc<dyn KyroCallable>,
        paren: &Token,
        arguments: &[Argument],
    ) -> Result<Vec<Value>, RuntimeError> {
        let param_names = func.parameter_names();
        let is_bound = func.is_bound();

        if param_names.is_empty() {
            let mut args = Vec::new();
            for arg in arguments {
                match arg {
                    Argument::Positional(expr) => {
                        args.push(expr.accept(self)?);
                    }
                    Argument::Keyword { name, .. } => {
                        return Err(self.raise_error(
                            "TypeError",
                            &format!(
                                "Keyword arguments are not supported by function '{}'.",
                                func.name()
                            ),
                            name.clone(),
                        ));
                    }
                }
            }

            if args.len() != func.arity() {
                return Err(self.raise_error(
                    "TypeError",
                    &format!(
                        "Expected {} arguments but got {}.",
                        func.arity(),
                        args.len()
                    ),
                    paren.clone(),
                ));
            }
            Ok(args)
        } else {
            let match_params = if is_bound {
                &param_names[1..]
            } else {
                &param_names[..]
            };

            let mut resolved_args = vec![None; match_params.len()];
            let mut positional_count = 0;

            for arg in arguments {
                match arg {
                    Argument::Positional(expr) => {
                        if positional_count >= match_params.len() {
                            return Err(self.raise_error(
                                "TypeError",
                                &format!(
                                    "Too many positional arguments passed to function '{}'.",
                                    func.name()
                                ),
                                paren.clone(),
                            ));
                        }
                        let val = expr.accept(self)?;
                        resolved_args[positional_count] = Some(val);
                        positional_count += 1;
                    }
                    Argument::Keyword { name, value } => {
                        let param_idx = match_params.iter().position(|p| p == &name.lexeme);
                        match param_idx {
                            Some(idx) => {
                                if resolved_args[idx].is_some() {
                                    return Err(self.raise_error(
                                        "TypeError",
                                        &format!(
                                            "Duplicate value provided for argument '{}'.",
                                            name.lexeme
                                        ),
                                        name.clone(),
                                    ));
                                }
                                let val = value.accept(self)?;
                                resolved_args[idx] = Some(val);
                            }
                            None => {
                                return Err(self.raise_error(
                                    "TypeError",
                                    &format!(
                                        "Unknown keyword argument '{}' on function '{}'.",
                                        name.lexeme,
                                        func.name()
                                    ),
                                    name.clone(),
                                ));
                            }
                        }
                    }
                }
            }

            for (i, param_name) in match_params.iter().enumerate() {
                if resolved_args[i].is_none() {
                    if let Some(def_val_res) = func.default_value(self, param_name) {
                        resolved_args[i] = Some(def_val_res?);
                    } else {
                        return Err(self.raise_error(
                            "TypeError",
                            &format!(
                                "Missing required argument '{}' for function '{}'.",
                                param_name,
                                func.name()
                            ),
                            paren.clone(),
                        ));
                    }
                }
            }

            Ok(resolved_args.into_iter().map(|o| o.unwrap()).collect())
        }
    }
}

fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Nil => false,
        Value::Bool(b) => *b,
        _ => true,
    }
}

fn is_equal(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Nil, Value::Nil) => true,
        (Value::Nil, _) => false,
        (Value::Bool(a), Value::Bool(b)) => a == b,
        (Value::Number(a), Value::Number(b)) => a == b,
        (Value::String(a), Value::String(b)) => a == b,
        (Value::Class(a), Value::Class(b)) => Rc::ptr_eq(a, b) || a.name == b.name,
        (Value::Callable(a), Value::Callable(b)) => Rc::ptr_eq(a, b),
        (Value::Instance(a), Value::Instance(b)) => Rc::ptr_eq(a, b),
        (Value::List(a), Value::List(b)) => {
            let a_borrow = a.borrow();
            let b_borrow = b.borrow();
            if a_borrow.len() != b_borrow.len() {
                return false;
            }
            for i in 0..a_borrow.len() {
                if !is_equal(&a_borrow[i], &b_borrow[i]) {
                    return false;
                }
            }
            true
        }
        (Value::Dict(a), Value::Dict(b)) => {
            let a_borrow = a.borrow();
            let b_borrow = b.borrow();
            if a_borrow.len() != b_borrow.len() {
                return false;
            }
            for (k, v) in a_borrow.iter() {
                if let Some(b_v) = b_borrow.get(k) {
                    if !is_equal(v, b_v) {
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

impl ExprVisitor<Result<Value, RuntimeError>> for Interpreter {
    fn visit_literal(&mut self, literal: &Literal) -> Result<Value, RuntimeError> {
        Ok(match literal {
            Literal::Number(n) => Value::Number(*n),
            Literal::String(s) => Value::String(s.clone()),
            Literal::Bool(b) => Value::Bool(*b),
            Literal::Nil => Value::Nil,
        })
    }

    fn visit_grouping(&mut self, expr: &Expr) -> Result<Value, RuntimeError> {
        expr.accept(self)
    }

    fn visit_unary(&mut self, operator: &Token, right: &Expr) -> Result<Value, RuntimeError> {
        self.current_token = operator.clone();
        let right = right.accept(self)?;
        match operator.r#type {
            TokenType::Minus => {
                if let Value::Instance(instance) = &right {
                    let method_opt = instance.borrow().class.find_method("__neg__");
                    if let Some(method) = method_opt {
                        let bound = method.bind(instance.clone());
                        return bound.call(self, Vec::new());
                    }
                }
                match right {
                    Value::Number(n) => Ok(Value::Number(-n)),
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operand must be a number.",
                        operator.clone(),
                    )),
                }
            }
            TokenType::Bang => Ok(Value::Bool(!is_truthy(&right))),
            TokenType::Tilde => {
                if let Value::Instance(instance) = &right {
                    let method_opt = instance.borrow().class.find_method("__invert__");
                    if let Some(method) = method_opt {
                        let bound = method.bind(instance.clone());
                        return bound.call(self, Vec::new());
                    }
                }
                match right {
                    Value::Number(n) => Ok(Value::Number((!(n as i64)) as f64)),
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operand must be a number.",
                        operator.clone(),
                    )),
                }
            }
            _ => unreachable!(),
        }
    }

    fn visit_binary(
        &mut self,
        left: &Expr,
        operator: &Token,
        right: &Expr,
    ) -> Result<Value, RuntimeError> {
        self.current_token = operator.clone();
        let left = left.accept(self)?;
        let right = right.accept(self)?;
        match operator.r#type {
            TokenType::Plus => {
                if let Some(res) = self.try_call_binary_op(&left, "__add__", &right) {
                    return res;
                }
                match (left, right) {
                    (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a + b)),
                    (Value::String(a), Value::String(b)) => Ok(Value::String(a + &b)),
                    (Value::List(a), Value::List(b)) => {
                        let mut new_list = a.borrow().clone();
                        new_list.extend(b.borrow().clone());
                        Ok(Value::List(Rc::new(RefCell::new(new_list))))
                    }
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operands must be two numbers, two strings, or two lists.",
                        operator.clone(),
                    )),
                }
            }
            TokenType::Minus => {
                if let Some(res) = self.try_call_binary_op(&left, "__sub__", &right) {
                    return res;
                }
                match (left, right) {
                    (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a - b)),
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operands must be numbers.",
                        operator.clone(),
                    )),
                }
            }
            TokenType::Star => {
                if let Some(res) = self.try_call_binary_op(&left, "__mul__", &right) {
                    return res;
                }
                match (left, right) {
                    (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a * b)),
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operands must be numbers.",
                        operator.clone(),
                    )),
                }
            }
            TokenType::Slash => {
                if let Some(res) = self.try_call_binary_op(&left, "__div__", &right) {
                    return res;
                }
                match (left, right) {
                    (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a / b)),
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operands must be numbers.",
                        operator.clone(),
                    )),
                }
            }
            TokenType::Percent => {
                if let Some(res) = self.try_call_binary_op(&left, "__mod__", &right) {
                    return res;
                }
                match (left, right) {
                    (Value::Number(a), Value::Number(b)) => {
                        if b == 0.0 {
                            return Err(self.raise_error(
                                "ValueError",
                                "Modulo division by zero.",
                                operator.clone(),
                            ));
                        }
                        Ok(Value::Number(a % b))
                    }
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operands must be numbers.",
                        operator.clone(),
                    )),
                }
            }
            TokenType::Ampersand => {
                if let Some(res) = self.try_call_binary_op(&left, "__and__", &right) {
                    return res;
                }
                match (left, right) {
                    (Value::Number(a), Value::Number(b)) => {
                        Ok(Value::Number(((a as i64) & (b as i64)) as f64))
                    }
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operands must be numbers.",
                        operator.clone(),
                    )),
                }
            }
            TokenType::Pipe => {
                if let Some(res) = self.try_call_binary_op(&left, "__or__", &right) {
                    return res;
                }
                match (left, right) {
                    (Value::Number(a), Value::Number(b)) => {
                        Ok(Value::Number(((a as i64) | (b as i64)) as f64))
                    }
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operands must be numbers.",
                        operator.clone(),
                    )),
                }
            }
            TokenType::Caret => {
                if let Some(res) = self.try_call_binary_op(&left, "__xor__", &right) {
                    return res;
                }
                match (left, right) {
                    (Value::Number(a), Value::Number(b)) => {
                        Ok(Value::Number(((a as i64) ^ (b as i64)) as f64))
                    }
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operands must be numbers.",
                        operator.clone(),
                    )),
                }
            }
            TokenType::LessLess => {
                if let Some(res) = self.try_call_binary_op(&left, "__lshift__", &right) {
                    return res;
                }
                match (left, right) {
                    (Value::Number(a), Value::Number(b)) => {
                        Ok(Value::Number(((a as i64) << (b as i64)) as f64))
                    }
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operands must be numbers.",
                        operator.clone(),
                    )),
                }
            }
            TokenType::GreaterGreater => {
                if let Some(res) = self.try_call_binary_op(&left, "__rshift__", &right) {
                    return res;
                }
                match (left, right) {
                    (Value::Number(a), Value::Number(b)) => {
                        Ok(Value::Number(((a as i64) >> (b as i64)) as f64))
                    }
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operands must be numbers.",
                        operator.clone(),
                    )),
                }
            }
            TokenType::Greater => {
                if let Some(res) = self.try_call_binary_op(&left, "__gt__", &right) {
                    return res;
                }
                match (left, right) {
                    (Value::Number(a), Value::Number(b)) => Ok(Value::Bool(a > b)),
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operands must be numbers.",
                        operator.clone(),
                    )),
                }
            }
            TokenType::GreaterEqual => {
                if let Some(res) = self.try_call_binary_op(&left, "__ge__", &right) {
                    return res;
                }
                match (left, right) {
                    (Value::Number(a), Value::Number(b)) => Ok(Value::Bool(a >= b)),
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operands must be numbers.",
                        operator.clone(),
                    )),
                }
            }
            TokenType::Less => {
                if let Some(res) = self.try_call_binary_op(&left, "__lt__", &right) {
                    return res;
                }
                match (left, right) {
                    (Value::Number(a), Value::Number(b)) => Ok(Value::Bool(a < b)),
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operands must be numbers.",
                        operator.clone(),
                    )),
                }
            }
            TokenType::LessEqual => {
                if let Some(res) = self.try_call_binary_op(&left, "__le__", &right) {
                    return res;
                }
                match (left, right) {
                    (Value::Number(a), Value::Number(b)) => Ok(Value::Bool(a <= b)),
                    _ => Err(self.raise_error(
                        "TypeError",
                        "Operands must be numbers.",
                        operator.clone(),
                    )),
                }
            }
            TokenType::EqualEqual => {
                if let Some(res) = self.try_call_binary_op(&left, "__eq__", &right) {
                    return res;
                }
                Ok(Value::Bool(is_equal(&left, &right)))
            }
            TokenType::BangEqual => {
                if let Some(res) = self.try_call_binary_op(&left, "__ne__", &right) {
                    return res;
                }
                if let Some(res) = self.try_call_binary_op(&left, "__eq__", &right) {
                    let eq_val = res?;
                    return Ok(Value::Bool(!is_truthy(&eq_val)));
                }
                Ok(Value::Bool(!is_equal(&left, &right)))
            }
            _ => unreachable!(),
        }
    }

    fn visit_variable(&mut self, name: &Token, id: usize) -> Result<Value, RuntimeError> {
        let val = self.look_up_variable(name, id)?;
        if let Value::Callable(ref func) = val {
            if func.is_property() {
                return func.call(self, Vec::new());
            }
        }
        Ok(val)
    }

    fn visit_assign(
        &mut self,
        name: &Token,
        value_expr: &Expr,
        id: usize,
    ) -> Result<Value, RuntimeError> {
        self.current_token = name.clone();
        let value = value_expr.accept(self)?;

        if let Some(distance) = self.locals.get(&id) {
            Environment::assign_at(
                self.environment.clone(),
                *distance,
                &name.lexeme,
                value.clone(),
            );
            Ok(value)
        } else if self
            .environment
            .borrow_mut()
            .assign(&name.lexeme, value.clone())
        {
            Ok(value)
        } else {
            Err(self.raise_error(
                "ValueError",
                &format!("Undefined variable '{}'.", name.lexeme),
                name.clone(),
            ))
        }
    }

    fn visit_multi_assign(
        &mut self,
        targets: &[Expr],
        values: &[Expr],
        _id: usize,
    ) -> Result<Value, RuntimeError> {
        let mut evaluated_values = Vec::new();
        for val_expr in values {
            evaluated_values.push(val_expr.accept(self)?);
        }

        let unpacked_values = if evaluated_values.len() == 1 && targets.len() > 1 {
            if let Value::List(ref list_ref) = evaluated_values[0] {
                list_ref.borrow().clone()
            } else {
                evaluated_values
            }
        } else {
            evaluated_values
        };

        if targets.len() > unpacked_values.len() {
            return Err(self.raise_error(
                "ValueError",
                &format!(
                    "Not enough values to unpack (expected {}, got {}).",
                    targets.len(),
                    unpacked_values.len()
                ),
                Token::new(
                    TokenType::Identifier,
                    "assignment".to_string(),
                    None,
                    self.current_token.line,
                ),
            ));
        }

        for (i, target) in targets.iter().enumerate() {
            let val = unpacked_values[i].clone();

            match target {
                Expr::Variable { name, id } => {
                    if let Some(distance) = self.locals.get(id) {
                        Environment::assign_at(
                            self.environment.clone(),
                            *distance,
                            &name.lexeme,
                            val,
                        );
                    } else if !self
                        .environment
                        .borrow_mut()
                        .assign(&name.lexeme, val.clone())
                    {
                        self.environment
                            .borrow_mut()
                            .define(name.lexeme.clone(), val);
                    }
                }
                Expr::Get { object, name } => {
                    let obj = object.accept(self)?;
                    if let Value::Instance(instance) = obj {
                        self.set_raw_attribute(instance, &name.lexeme, val)?;
                    }
                }
                Expr::Subscript { object, index, .. } => {
                    let obj = object.accept(self)?;
                    let idx = index.accept(self)?;
                    if let Value::List(list) = obj {
                        if let Value::Number(num) = idx {
                            list.borrow_mut()[num as usize] = val;
                        }
                    } else if let Value::Dict(dict) = obj {
                        dict.borrow_mut().insert(idx.to_string(), val);
                    }
                }
                _ => {}
            }
        }

        Ok(Value::List(Rc::new(RefCell::new(unpacked_values))))
    }

    fn visit_logical(
        &mut self,
        left: &Expr,
        operator: &Token,
        right: &Expr,
    ) -> Result<Value, RuntimeError> {
        let left = left.accept(self)?;

        match operator.r#type {
            TokenType::Or => {
                if is_truthy(&left) {
                    return Ok(left);
                }
            }
            TokenType::And => {
                if !is_truthy(&left) {
                    return Ok(left);
                }
            }
            _ => unreachable!(),
        }

        right.accept(self)
    }

    fn visit_ternary(
        &mut self,
        condition: &Expr,
        then_branch: &Expr,
        else_branch: &Expr,
        _id: usize,
    ) -> Result<Value, RuntimeError> {
        let cond_val = condition.accept(self)?;
        if is_truthy(&cond_val) {
            then_branch.accept(self)
        } else {
            else_branch.accept(self)
        }
    }

    fn visit_call(
        &mut self,
        callee: &Expr,
        paren: &Token,
        arguments: &[Argument],
    ) -> Result<Value, RuntimeError> {
        self.current_token = paren.clone();
        let callee = callee.accept(self)?;

        match callee {
            Value::Callable(func) => {
                let args = self.resolve_callable_arguments(&func, paren, arguments)?;
                func.call(self, args)
            }

            Value::Class(class) => {
                let instance = Rc::new(RefCell::new(KyroInstance {
                    class: class.clone(),
                    fields: std::collections::HashMap::new(),
                }));

                let initializer = class.find_method("__init__");
                let args = if let Some(init) = &initializer {
                    let bound_init = init.bind(instance.clone());
                    let init_callable: Rc<dyn KyroCallable> = Rc::new(bound_init);
                    self.resolve_callable_arguments(&init_callable, paren, arguments)?
                } else {
                    if !arguments.is_empty() {
                        return Err(self.raise_error(
                            "TypeError",
                            "Expected 0 arguments but got some.",
                            paren.clone(),
                        ));
                    }
                    Vec::new()
                };

                if let Some(init) = initializer {
                    let bound = init.bind(instance.clone());
                    bound.call(self, args)?;
                }

                Ok(Value::Instance(instance))
            }

            Value::Instance(instance) => {
                let call_opt = instance.borrow().class.find_method("__call__");
                let class_name = instance.borrow().class.name.clone();

                if let Some(call_method) = call_opt {
                    let bound = call_method.bind(instance.clone());
                    let bound_callable: Rc<dyn KyroCallable> = Rc::new(bound);
                    let args =
                        self.resolve_callable_arguments(&bound_callable, paren, arguments)?;
                    bound_callable.call(self, args)
                } else {
                    Err(self.raise_error(
                        "TypeError",
                        &format!("Instance of '{}' is not callable.", class_name),
                        paren.clone(),
                    ))
                }
            }

            _ => Err(self.raise_error(
                "TypeError",
                "Can only call functions, classes, and callable instances.",
                paren.clone(),
            )),
        }
    }

    fn visit_get(&mut self, object: &Expr, name: &Token) -> Result<Value, RuntimeError> {
        self.current_token = name.clone();
        let obj = object.accept(self)?;

        match obj {
            Value::Instance(instance) => {
                let getattr_opt = if name.lexeme != "__getattribute__" {
                    instance.borrow().class.find_method("__getattribute__")
                } else {
                    None
                };

                if let Some(getattr_method) = getattr_opt {
                    let bound = getattr_method.bind(instance.clone());
                    return bound.call(self, vec![Value::String(name.lexeme.clone())]);
                }
                self.get_raw_attribute(instance, &name.lexeme)
            }
            Value::List(list) => primitives::get_list_method(list.clone(), name),
            Value::Dict(dict) => primitives::get_dict_method(dict.clone(), name),
            Value::String(s) => primitives::get_string_method(s.clone(), name),
            Value::Number(n) => primitives::get_number_method(n, name),
            Value::Callable(callable) => {
                if name.lexeme == "__name__" {
                    Ok(Value::String(callable.name().to_string()))
                } else if name.lexeme == "__doc__" {
                    let doc_val = callable
                        .doc()
                        .map_or(Value::Nil, |doc_str| Value::String(doc_str.to_string()));
                    Ok(doc_val)
                } else {
                    Err(self.raise_error(
                        "AttributeError",
                        &format!("Undefined property '{}' on callable.", name.lexeme),
                        name.clone(),
                    ))
                }
            }
            Value::Class(class) => {
                if name.lexeme == "__name__" {
                    Ok(Value::String(class.name.clone()))
                } else if name.lexeme == "__doc__" {
                    let doc_val = class
                        .doc
                        .as_ref()
                        .map_or(Value::Nil, |doc_str| Value::String(doc_str.clone()));
                    Ok(doc_val)
                } else if let Some(val) = class.class_variables.borrow().get(&name.lexeme) {
                    Ok(val.clone())
                } else if let Some(method) = class.find_method(&name.lexeme) {
                    if method.is_property() {
                        return method.call(self, Vec::new());
                    }
                    Ok(Value::Callable(Rc::new(method)))
                } else {
                    Err(self.raise_error(
                        "AttributeError",
                        &format!("Undefined property '{}' on class.", name.lexeme),
                        name.clone(),
                    ))
                }
            }
            _ => Err(self.raise_error(
                "TypeError",
                "Only instances, lists, dictionaries, strings, and numbers have properties.",
                name.clone(),
            )),
        }
    }

    fn visit_set(
        &mut self,
        object: &Expr,
        name: &Token,
        value: &Expr,
    ) -> Result<Value, RuntimeError> {
        self.current_token = name.clone();
        let obj = object.accept(self)?;
        let val = value.accept(self)?;

        match obj {
            Value::Instance(instance) => {
                let setattr_opt = if name.lexeme != "__setattribute__" {
                    instance.borrow().class.find_method("__setattribute__")
                } else {
                    None
                };

                if let Some(setattr_method) = setattr_opt {
                    let bound = setattr_method.bind(instance.clone());
                    bound.call(self, vec![Value::String(name.lexeme.clone()), val.clone()])?;
                    return Ok(val);
                }

                self.set_raw_attribute(instance, &name.lexeme, val)
            }
            _ => Err(self.raise_error("TypeError", "Only instances have fields.", name.clone())),
        }
    }

    fn visit_this(&mut self, keyword: &Token, id: usize) -> Result<Value, RuntimeError> {
        self.look_up_variable(keyword, id)
    }

    fn visit_super(
        &mut self,
        keyword: &Token,
        method: &Token,
        id: usize,
    ) -> Result<Value, RuntimeError> {
        let distance = self.locals.get(&id).cloned().unwrap_or(0);

        let superclass_val = Environment::get_at(self.environment.clone(), distance, "super");

        let instance_val =
            Environment::get_at(self.environment.clone(), distance.saturating_sub(1), "self")
                .or_else(|| self.environment.borrow().get("self"))
                .ok_or_else(|| {
                    self.raise_error(
                        "ValueError",
                        "Internal error: instance 'self' not found in environment.",
                        keyword.clone(),
                    )
                })?;

        let instance = match instance_val {
            Value::Instance(inst) => inst,
            _ => unreachable!(),
        };

        if method.lexeme == "__getattribute__" {
            if let Some(Value::Class(superclass)) = superclass_val {
                if let Some(superclass_method) = superclass.find_method("__getattribute__") {
                    let bound_method = superclass_method.bind(instance.clone());
                    return Ok(Value::Callable(Rc::new(bound_method)));
                }
            }
            return Ok(Value::Callable(Rc::new(RawGetAttributeFn { instance })));
        }

        if method.lexeme == "__setattribute__" {
            if let Some(Value::Class(superclass)) = superclass_val {
                if let Some(superclass_method) = superclass.find_method("__setattribute__") {
                    let bound_method = superclass_method.bind(instance.clone());
                    return Ok(Value::Callable(Rc::new(bound_method)));
                }
            }
            return Ok(Value::Callable(Rc::new(RawSetAttributeFn { instance })));
        }

        let superclass = match superclass_val {
            Some(Value::Class(cls)) => cls,
            _ => {
                return Err(self.raise_error(
                    "AttributeError",
                    "No superclass available.",
                    keyword.clone(),
                ));
            }
        };

        if let Some(superclass_method) = superclass.find_method(&method.lexeme) {
            let bound_method = superclass_method.bind(instance.clone());
            Ok(Value::Callable(Rc::new(bound_method)))
        } else {
            Err(self.raise_error(
                "AttributeError",
                &format!("Undefined property '{}'.", method.lexeme),
                method.clone(),
            ))
        }
    }

    fn visit_list(&mut self, elements: &[Expr], _id: usize) -> Result<Value, RuntimeError> {
        let vals: Result<Vec<Value>, RuntimeError> =
            elements.iter().map(|elem| elem.accept(self)).collect();
        Ok(Value::List(Rc::new(RefCell::new(vals?))))
    }

    fn visit_list_comprehension(
        &mut self,
        element: &Expr,
        var_name: &Token,
        collection: &Expr,
        guard: &Option<Box<Expr>>,
        _id: usize,
    ) -> Result<Value, RuntimeError> {
        let col_val = collection.accept(self)?;
        let mut result = Vec::new();

        let elements: Vec<Value> = match col_val {
            Value::List(list) => list.borrow().clone(),
            Value::Dict(dict) => dict
                .borrow()
                .keys()
                .map(|k| Value::String(k.clone()))
                .collect(),
            Value::Instance(instance) => {
                let mut items = Vec::new();
                let next_method_opt = instance.borrow().class.find_method("__next__");
                if let Some(next_method) = next_method_opt {
                    loop {
                        let bound = next_method.bind(instance.clone());
                        let item = bound.call(self, Vec::new())?;
                        if let Value::Nil = item {
                            break;
                        }
                        items.push(item);
                    }
                } else {
                    return Err(self.raise_error(
                        "TypeError",
                        "Object is not iterable in list comprehension.",
                        var_name.clone(),
                    ));
                }
                items
            }
            _ => {
                return Err(self.raise_error(
                    "TypeError",
                    "Only lists, dicts, and iterators are iterable in list comprehensions.",
                    var_name.clone(),
                ));
            }
        };

        let comp_env = Rc::new(RefCell::new(Environment::from_enclosing(
            self.environment.clone(),
        )));
        let previous_env = std::mem::replace(&mut self.environment, comp_env.clone());

        for item in elements {
            comp_env.borrow_mut().define(var_name.lexeme.clone(), item);

            let include = if let Some(g) = guard {
                is_truthy(&g.accept(self)?)
            } else {
                true
            };

            if include {
                let elem_val = element.accept(self)?;
                result.push(elem_val);
            }
        }

        self.environment = previous_env;

        Ok(Value::List(Rc::new(RefCell::new(result))))
    }

    fn visit_dict(&mut self, entries: &[(Expr, Expr)], _id: usize) -> Result<Value, RuntimeError> {
        let mut map = HashMap::new();
        for (key_expr, val_expr) in entries {
            let key_val = key_expr.accept(self)?;
            let val_val = val_expr.accept(self)?;
            let key_str = match key_val {
                Value::String(s) => s,
                other => other.to_string(),
            };
            map.insert(key_str, val_val);
        }
        Ok(Value::Dict(Rc::new(RefCell::new(map))))
    }

    fn visit_subscript(
        &mut self,
        object: &Expr,
        index: &Expr,
        paren: &Token,
        _id: usize,
    ) -> Result<Value, RuntimeError> {
        self.current_token = paren.clone();
        let obj = object.accept(self)?;
        let idx = index.accept(self)?;

        match obj {
            Value::Instance(instance) => {
                let getitem_opt = instance.borrow().class.find_method("__getitem__");
                if let Some(getitem_method) = getitem_opt {
                    let bound = getitem_method.bind(instance.clone());
                    return bound.call(self, vec![idx]);
                }
                Err(self.raise_error(
                    "TypeError",
                    "Instance does not support subscript indexing.",
                    paren.clone(),
                ))
            }
            Value::List(list) => {
                let borrowed = list.borrow();
                match idx {
                    Value::Number(num) => {
                        let i = num as usize;
                        if num < 0.0 || i >= borrowed.len() {
                            return Err(self.raise_error(
                                "IndexError",
                                "List index out of bounds.",
                                paren.clone(),
                            ));
                        }
                        Ok(borrowed[i].clone())
                    }
                    Value::Slice { start, end, step } => {
                        let len = borrowed.len() as i64;
                        let step_val = step.unwrap_or(1.0) as i64;
                        if step_val == 0 {
                            return Err(self.raise_error("ValueError", "Slice step cannot be zero.", paren.clone()));
                        }

                        let mut start_idx = match start {
                            Some(s) => if s < 0.0 { (len + s as i64).max(0) } else { (s as i64).min(len) },
                            None => if step_val > 0 { 0 } else { len - 1 },
                        };

                        let end_idx = match end {
                            Some(e) => if e < 0.0 { (len + e as i64).max(0) } else { (e as i64).min(len) },
                            None => if step_val > 0 { len } else { -1 },
                        };

                        let mut result = Vec::new();
                        if step_val > 0 {
                            while start_idx < end_idx && start_idx < len {
                                result.push(borrowed[start_idx as usize].clone());
                                start_idx += step_val;
                            }
                        } else {
                            while start_idx > end_idx && start_idx >= 0 {
                                result.push(borrowed[start_idx as usize].clone());
                                start_idx += step_val;
                            }
                        }
                        Ok(Value::List(Rc::new(RefCell::new(result))))
                    }
                    _ => Err(self.raise_error("TypeError", "List index must be a number or slice.", paren.clone())),
                }
            }
            Value::String(s) => {
                let chars: Vec<char> = s.chars().collect();
                match idx {
                    Value::Number(num) => {
                        let i = num as usize;
                        if num < 0.0 || i >= chars.len() {
                            return Err(self.raise_error("IndexError", "String index out of bounds.", paren.clone()));
                        }
                        Ok(Value::String(chars[i].to_string()))
                    }
                    Value::Slice { start, end, step } => {
                        let len = chars.len() as i64;
                        let step_val = step.unwrap_or(1.0) as i64;
                        if step_val == 0 {
                            return Err(self.raise_error("ValueError", "Slice step cannot be zero.", paren.clone()));
                        }

                        let mut start_idx = match start {
                            Some(s) => if s < 0.0 { (len + s as i64).max(0) } else { (s as i64).min(len) },
                            None => if step_val > 0 { 0 } else { len - 1 },
                        };

                        let end_idx = match end {
                            Some(e) => if e < 0.0 { (len + e as i64).max(0) } else { (e as i64).min(len) },
                            None => if step_val > 0 { len } else { -1 },
                        };

                        let mut result = String::new();
                        if step_val > 0 {
                            while start_idx < end_idx && start_idx < len {
                                result.push(chars[start_idx as usize]);
                                start_idx += step_val;
                            }
                        } else {
                            while start_idx > end_idx && start_idx >= 0 {
                                result.push(chars[start_idx as usize]);
                                start_idx += step_val;
                            }
                        }
                        Ok(Value::String(result))
                    }
                    _ => primitives::get_string_method(s, paren),
                }
            }
            Value::Dict(dict) => {
                let borrowed = dict.borrow();
                let key_str = match idx {
                    Value::String(s) => s,
                    _ => idx.to_string(),
                };
                if let Some(val) = borrowed.get(&key_str) {
                    Ok(val.clone())
                } else {
                    Ok(Value::Nil)
                }
            }
            _ => Err(self.raise_error(
                "TypeError",
                "Only lists, dictionaries, strings, and custom instances support subscript indexing.",
                paren.clone(),
            )),
        }
    }

    fn visit_subscript_assign(
        &mut self,
        object: &Expr,
        index: &Expr,
        value: &Expr,
        paren: &Token,
        _id: usize,
    ) -> Result<Value, RuntimeError> {
        self.current_token = paren.clone();
        let obj = object.accept(self)?;
        let idx = index.accept(self)?;
        let val = value.accept(self)?;

        match obj {
            Value::Instance(instance) => {
                let setitem_opt = instance.borrow().class.find_method("__setitem__");
                if let Some(setitem_method) = setitem_opt {
                    let bound = setitem_method.bind(instance.clone());
                    bound.call(self, vec![idx, val.clone()])?;
                    return Ok(val);
                }
                Err(self.raise_error(
                    "TypeError",
                    "Instance does not support subscript assignment.",
                    paren.clone(),
                ))
            }
            Value::List(list) => {
                let mut borrowed = list.borrow_mut();
                let num = match idx {
                    Value::Number(n) => n,
                    _ => {
                        return Err(self.raise_error(
                            "TypeError",
                            "List index must be a number.",
                            paren.clone(),
                        ));
                    }
                };

                let i = num as usize;
                if num < 0.0 || i >= borrowed.len() {
                    return Err(self.raise_error(
                        "IndexError",
                        "List index out of bounds.",
                        paren.clone(),
                    ));
                }
                borrowed[i] = val.clone();
                Ok(val)
            }
            Value::Dict(dict) => {
                let mut borrowed = dict.borrow_mut();
                let key_str = match idx {
                    Value::String(s) => s,
                    _ => idx.to_string(),
                };
                borrowed.insert(key_str, val.clone());
                Ok(val)
            }
            _ => Err(self.raise_error(
                "TypeError",
                "Only lists, dictionaries, and custom instances support subscript assignment.",
                paren.clone(),
            )),
        }
    }

    fn visit_slice(
        &mut self,
        start: &Option<Box<Expr>>,
        end: &Option<Box<Expr>>,
        step: &Option<Box<Expr>>,
        _id: usize,
    ) -> Result<Value, RuntimeError> {
        let s = match start {
            Some(e) => Some(match e.accept(self)? {
                Value::Number(n) => n,
                _ => {
                    return Err(self.raise_error(
                        "TypeError",
                        "Slice start must be a number.",
                        self.current_token.clone(),
                    ));
                }
            }),
            None => None,
        };
        let e = match end {
            Some(e) => Some(match e.accept(self)? {
                Value::Number(n) => n,
                _ => {
                    return Err(self.raise_error(
                        "TypeError",
                        "Slice end must be a number.",
                        self.current_token.clone(),
                    ));
                }
            }),
            None => None,
        };
        let st = match step {
            Some(e) => Some(match e.accept(self)? {
                Value::Number(n) => n,
                _ => {
                    return Err(self.raise_error(
                        "TypeError",
                        "Slice step must be a number.",
                        self.current_token.clone(),
                    ));
                }
            }),
            None => None,
        };
        Ok(Value::Slice {
            start: s,
            end: e,
            step: st,
        })
    }

    fn visit_interpolate(&mut self, parts: &[Expr], _id: usize) -> Result<Value, RuntimeError> {
        let mut result = String::new();
        for part in parts {
            let val = part.accept(self)?;
            result.push_str(&val.to_string());
        }
        Ok(Value::String(result))
    }

    fn visit_lambda(
        &mut self,
        params: &[Parameter],
        body: &[Stmt],
        _id: usize,
    ) -> Result<Value, RuntimeError> {
        let stmt = Stmt::Function {
            name: Token::new(TokenType::Identifier, "anonymous".to_string(), None, 0),
            params: params.to_vec(),
            body: body.to_vec(),
            doc: None,
            is_property: false,
            decorators: Vec::new(),
        };
        let function = KyroFunction::new(stmt, self.environment.clone(), false, None);
        Ok(Value::Callable(Rc::new(function)))
    }
}
