use std::{cell::RefCell, rc::Rc};

use crate::interpreter::{
    callable::KyroCallable,
    chunk::{DefaultValue, Proto},
    environment::EnvRef,
    gc::{Node, Visit},
    instance::KyroInstance,
    interpreter::Interpreter,
    runtime_error::RuntimeError,
    value::Value,
};

pub enum Upvalue {
    Open(usize),
    Closed(Value),
}

pub type UpvalueRef = Rc<RefCell<Upvalue>>;

#[derive(Clone)]
pub struct KyroFunction {
    pub proto: Rc<Proto>,
    pub upvalues: Rc<[UpvalueRef]>,
    defaults: Rc<[KyroFunction]>,
    pub globals: EnvRef,
    pub bound_instance: Option<Rc<RefCell<KyroInstance>>>,
    pub decorated_delegate: Option<Rc<dyn KyroCallable>>,
}

impl Proto {
    pub fn computed_defaults(&self) -> impl Iterator<Item = &Rc<Proto>> {
        self.params.iter().filter_map(|param| match &param.default {
            Some(DefaultValue::Computed(proto)) => Some(proto),
            _ => None,
        })
    }
}

impl KyroFunction {
    pub fn new(
        proto: Rc<Proto>,
        upvalues: Rc<[UpvalueRef]>,
        defaults: Rc<[KyroFunction]>,
        globals: EnvRef,
    ) -> Self {
        Self {
            proto,
            upvalues,
            defaults,
            globals,
            bound_instance: None,
            decorated_delegate: None,
        }
    }

    pub fn trace(&self, visit: &mut Visit) {
        visit(Node::Upvalues(self.upvalues.clone()));
        visit(Node::Defaults(self.defaults.clone()));
        visit(Node::Environment(self.globals.clone()));
        if let Some(instance) = &self.bound_instance {
            visit(Node::Instance(instance.clone()));
        }
        if let Some(delegate) = &self.decorated_delegate {
            visit(Node::Callable(delegate.clone()));
        }
    }

    pub fn bind(mut self, instance: Rc<RefCell<KyroInstance>>) -> Self {
        self.bound_instance = Some(instance);
        self
    }

    pub fn accepts_directly(&self, count: usize) -> bool {
        let params = self.proto.params.len();
        let expected = params.saturating_sub(usize::from(self.is_bound()));
        count == expected && self.decorated_delegate.is_none()
    }
}

impl KyroCallable for KyroFunction {
    fn arity(&self) -> usize {
        let params = &self.proto.params;
        let required = params.iter().filter(|p| p.default.is_none()).count();
        required.saturating_sub(usize::from(self.is_bound()))
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        interpreter.call_function(self, arguments)
    }

    fn name(&self) -> &str {
        &self.proto.name
    }

    fn doc(&self) -> Option<&str> {
        self.proto.doc.as_deref()
    }

    fn parameter_names(&self) -> Vec<String> {
        self.proto.params.iter().map(|p| p.name.clone()).collect()
    }

    fn default_value(
        &self,
        interpreter: &mut Interpreter,
        param_name: &str,
    ) -> Option<Result<Value, RuntimeError>> {
        let mut computed = self.defaults.iter();
        for param in &self.proto.params {
            let function = match &param.default {
                Some(DefaultValue::Computed(_)) => computed.next(),
                _ => None,
            };
            if param.name == param_name {
                return match (&param.default, function) {
                    (Some(DefaultValue::Constant(value)), _) => Some(Ok(value.clone())),
                    (_, Some(function)) => Some(function.call(interpreter, Vec::new())),
                    _ => None,
                };
            }
        }
        None
    }

    fn is_bound(&self) -> bool {
        self.bound_instance.is_some()
    }

    fn is_property(&self) -> bool {
        self.proto.is_property
    }

    fn trace(&self, visit: &mut Visit) {
        self.trace(visit);
    }

    fn as_function(&self) -> Option<&KyroFunction> {
        Some(self)
    }
}
