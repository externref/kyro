use crate::interpreter::{
    function::KyroFunction, gc::Visit, interpreter::Interpreter, runtime_error::RuntimeError,
    value::Value,
};

pub trait KyroCallable {
    // interface for callable entities in kyro, includes functions and classes + instances.
    fn arity(&self) -> usize;
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError>;

    fn name(&self) -> &str;

    fn doc(&self) -> Option<&str> {
        None
    }
    fn parameter_names(&self) -> Vec<String> {
        Vec::new()
    }

    fn default_value(
        &self,
        _interpreter: &mut Interpreter,
        _param_name: &str,
    ) -> Option<Result<Value, RuntimeError>> {
        None
    }

    fn is_bound(&self) -> bool {
        false
    }

    fn is_property(&self) -> bool {
        false
    }

    fn trace(&self, _visit: &mut Visit) {}

    fn as_function(&self) -> Option<&KyroFunction> {
        None
    }

    #[cfg(feature = "canvas")]
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        None
    }
}
