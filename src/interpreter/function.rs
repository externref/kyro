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
    parser::{
        stmt::Stmt,
        tokens::{Token, TokenType},
    },
};

#[derive(Clone)]
pub struct KyroFunction {
    pub declaration: Stmt,
    pub closure: EnvRef,
    pub is_initializer: bool,
    pub bound_instance: Option<Rc<RefCell<KyroInstance>>>,
    pub doc: Option<String>,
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
        }
    }

    pub fn bind(&self, instance: Rc<RefCell<KyroInstance>>) -> Self {
        let mut environment = Environment::from_enclosing(self.closure.clone());
        environment.define("self".to_string(), Value::Instance(instance.clone()));
        Self {
            declaration: self.declaration.clone(),
            closure: Rc::new(RefCell::new(environment)),
            is_initializer: self.is_initializer,
            bound_instance: Some(instance),
            doc: self.doc.clone(),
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
        let mut environment = Environment::from_enclosing(self.closure.clone());
        match &self.declaration {
            Stmt::Function {
                params,
                return_type,
                body,
                ..
            } => {
                let mut full_args = Vec::new();
                if let Some(instance) = &self.bound_instance {
                    full_args.push(Value::Instance(instance.clone()));
                    full_args.extend(arguments);
                } else {
                    full_args = arguments;
                }

                for (param, argument) in params.iter().zip(full_args) {
                    if let Some(type_sig) = &param.r#type {
                        if !interpreter.check_type_signature(&argument, type_sig) {
                            return Err(interpreter.raise_error(
                                "TypeError",
                                &format!(
                                    "Expected matching type for parameter '{}', got '{}'.",
                                    param.name.lexeme, argument
                                ),
                                param.name.clone(),
                            ));
                        }
                    }
                    environment.define(param.name.lexeme.clone(), argument);
                }

                let result = interpreter.execute_block(body, Rc::new(RefCell::new(environment)));

                let return_val = match result {
                    Ok(_) => Value::Nil,
                    Err(RuntimeError::Return(value)) => value,
                    Err(error) => return Err(error),
                };

                // Enforce declared return type validation constraints
                if let Some(expected_return_type) = return_type {
                    if !interpreter.check_type_signature(&return_val, expected_return_type) {
                        return Err(interpreter.raise_error(
                            "TypeError",
                            &format!(
                                "Function '{}' returned value of type that does not match expected return type signature.",
                                self.name()
                            ),
                            Token::new(TokenType::Identifier, self.name().to_string(), None, 0),
                        ));
                    }
                }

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
}
