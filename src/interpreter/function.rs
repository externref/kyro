use std::{cell::RefCell, rc::Rc};

use crate::{
    interpreter::{
        callable::KyroCallable,
        environment::{EnvRef, Environment},
        instance::KyroInstance,
        interpreter::Interpreter,
        runtime_error::RuntimeError,
        value::Value,
    },
    parser::stmt::Stmt,
};

#[derive(Clone)]
pub struct KyroFunction {
    pub declaration: Stmt,
    pub closure: EnvRef,
    pub is_initializer: bool,
    pub bound_instance: Option<Rc<RefCell<KyroInstance>>>,
    pub doc: Option<String>,
    pub decorated_delegate: Option<Rc<dyn KyroCallable>>,
}

impl KyroFunction {
    pub fn new(
        declaration: Stmt,
        closure: EnvRef,
        is_initializer: bool,
        doc: Option<String>,
    ) -> Self {
        Self {
            declaration,
            closure,
            is_initializer,
            bound_instance: None,
            doc,
            decorated_delegate: None,
        }
    }

    pub fn bind(&self, instance: Rc<RefCell<KyroInstance>>) -> Self {
        let mut environment = Environment::from_enclosing(self.closure.clone());
        environment.define("self".to_string(), Value::Instance(instance.clone())); // clones instance's scope to the method call into `self` argument.
        Self {
            declaration: self.declaration.clone(),
            closure: Rc::new(RefCell::new(environment)),
            is_initializer: self.is_initializer,
            bound_instance: Some(instance),
            doc: self.doc.clone(),
            decorated_delegate: self.decorated_delegate.clone(),
        }
    }
}

impl KyroCallable for KyroFunction {
    fn arity(&self) -> usize {
        match &self.declaration {
            Stmt::Function { params, .. } => {
                let total = params.iter().filter(|p| p.default_value.is_none()).count();
                if self.bound_instance.is_some() {
                    total.saturating_sub(1)
                } else {
                    total
                }
            }
            _ => unreachable!(),
        }
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut full_args = Vec::new();
        if let Some(instance) = &self.bound_instance {
            full_args.push(Value::Instance(instance.clone()));
            full_args.extend(arguments);
        } else {
            full_args = arguments;
        }

        if let Some(ref delegate) = self.decorated_delegate {
            return delegate.call(interpreter, full_args);
        }

        let mut environment = Environment::from_enclosing(self.closure.clone());
        match &self.declaration {
            Stmt::Function { params, body, .. } => {
                for (param, argument) in params.iter().zip(full_args) {
                    environment.define(param.name.lexeme.clone(), argument);
                }

                let result = interpreter.execute_block(body, Rc::new(RefCell::new(environment)));

                let return_val = match result {
                    Ok(_) => Value::Nil,
                    Err(RuntimeError::Return(value)) => value, // return values are returned as errors for a proper flag
                    Err(error) => return Err(error),
                };

                if self.is_initializer {
                    if let Some(instance) = &self.bound_instance {
                        Ok(Value::Instance(instance.clone()))
                    } else {
                        Ok(return_val)
                    }
                } else {
                    Ok(return_val)
                }
            }

            _ => unreachable!(),
        }
    }

    fn name(&self) -> &str {
        match &self.declaration {
            Stmt::Function { name, .. } => &name.lexeme,
            _ => unreachable!(),
        }
    }

    fn doc(&self) -> Option<&str> {
        self.doc.as_deref()
    }

    fn parameter_names(&self) -> Vec<String> {
        match &self.declaration {
            Stmt::Function { params, .. } => params.iter().map(|p| p.name.lexeme.clone()).collect(),
            _ => unreachable!(),
        }
    }

    fn default_value(
        &self,
        _interpreter: &mut Interpreter,
        param_name: &str,
    ) -> Option<Result<Value, RuntimeError>> {
        match &self.declaration {
            Stmt::Function { params, .. } => {
                let param = params.iter().find(|p| p.name.lexeme == param_name)?;
                let default_expr = param.default_value.as_ref()?;

                let previous_env = _interpreter.environment.clone();
                _interpreter.environment = self.closure.clone();
                let result = _interpreter.interpret(default_expr);

                _interpreter.environment = previous_env;

                Some(result)
            }
            _ => unreachable!(),
        }
    }

    fn is_bound(&self) -> bool {
        self.bound_instance.is_some()
    }

    fn is_property(&self) -> bool {
        match &self.declaration {
            Stmt::Function { is_property, .. } => *is_property,
            _ => false,
        }
    }
}
