use super::{
    member_names,
    native::{Arguments, Object, Result},
};
use crate::{
    interpreter::{
        callable::KyroCallable,
        class::KyroClass,
        function::KyroFunction,
        instance::KyroInstance,
        interpreter::Interpreter,
        value::{Map, Value},
    },
    parser::tokens::{Token, TokenType},
};
use std::{collections::BTreeMap, rc::Rc};

pub fn get_module() -> Value {
    Object::new()
        .field("__name__", Value::String("std:inspect".to_string()))
        .method("type_name", &[("value", None)], (), |_, _, mut a| {
            Ok(Value::String(type_name(&a.next())))
        })
        .method("parameters", &[("function", None)], (), parameters)
        .method("signature", &[("function", None)], (), signature)
        .method("is_async", &[("function", None)], (), |_, i, mut a| {
            let (callable, _) = callable(i, &a.next(), "is_async")?;
            let function = callable.and_then(|c| c.as_function().map(|f| f.proto.is_async));
            Ok(Value::Bool(function.unwrap_or(false)))
        })
        .method(
            "call",
            &[
                ("function", None),
                ("arguments", Some(|| Value::list(Vec::new()))),
            ],
            (),
            call,
        )
        .method("fields", &[("value", None)], (), fields)
        .method("methods", &[("value", None)], (), methods)
        .method("properties", &[("value", None)], (), |_, i, mut a| {
            let value = a.next();
            let class = class_of(i, &value, "properties")?;
            let names = class_functions(&class).into_iter();
            let names = names.filter(|(_, function)| function.is_property());
            Ok(Value::list(
                names.map(|(name, _)| Value::String(name)).collect(),
            ))
        })
        .method(
            "has",
            &[("value", None), ("name", None)],
            (),
            |_, i, mut a| {
                let (value, name) = (a.next(), a.string(i)?);
                Ok(Value::Bool(has(&value, &name)))
            },
        )
        .method(
            "get",
            &[
                ("value", None),
                ("name", None),
                ("default", Some(|| Value::Nil)),
            ],
            (),
            |_, i, mut a| {
                let (value, name) = (a.next(), a.string(i)?);
                if !has(&value, &name) {
                    return Ok(a.next());
                }
                let token = name_token(i, &name);
                i.attribute(value, &token)
            },
        )
        .method(
            "set",
            &[("instance", None), ("name", None), ("value", None)],
            (),
            |_, i, mut a| {
                let (instance, name) = (a.next(), a.string(i)?);
                let token = name_token(i, &name);
                i.set_attribute(instance, &token, a.next())
            },
        )
        .method("superclasses", &[("class", None)], (), |_, i, mut a| {
            let class = class(i, a.next(), "superclasses")?;
            let superclasses = class.superclasses.iter().cloned().map(Value::Class);
            Ok(Value::list(superclasses.collect()))
        })
        .method(
            "is_subclass",
            &[("class", None), ("parent", None)],
            (),
            |_, i, mut a| {
                let child = class(i, a.next(), "is_subclass")?;
                let parent = class(i, a.next(), "is_subclass")?;
                Ok(Value::Bool(inherits(&child, &parent)))
            },
        )
        .method("copy", &[("instance", None)], (), |_, i, mut a| {
            let Value::Instance(instance) = a.next() else {
                return type_error(i, "Argument to copy() must be an instance.");
            };
            let instance = instance.borrow();
            let copy = KyroInstance::create(instance.class.clone(), instance.fields.clone());
            Ok(Value::Instance(copy))
        })
        .build(
            "inspect",
            Some("This module looks into functions, classes and values while a script runs."),
        )
}

fn type_error<T>(i: &Interpreter, message: &str) -> Result<T> {
    Err(i.raise_error("TypeError", message, i.current_token()))
}

fn name_token(i: &Interpreter, name: &str) -> Token {
    i.current_token().replaced(TokenType::Identifier, name)
}

fn type_name(value: &Value) -> String {
    let name = match value {
        Value::Number(_) => "Number",
        Value::String(_) => "String",
        Value::Bool(_) => "Bool",
        Value::Nil => "Nil",
        Value::Callable(_) => "Callable",
        Value::Class(_) => "Class",
        Value::Instance(instance) => return instance.borrow().class.name.clone(),
        Value::List(_) => "List",
        Value::Dict(_) => "Dict",
        Value::Task(_) => "Task",
        Value::Slice(_) | Value::Undefined => "Object",
    };
    name.to_string()
}

type Callable = Rc<dyn KyroCallable>;

fn callable(i: &Interpreter, value: &Value, name: &str) -> Result<(Option<Callable>, usize)> {
    let found = match value {
        Value::Callable(callable) => {
            return Ok((Some(callable.clone()), callable.is_bound().into()));
        }
        Value::Class(class) => match class.find_method("__init__") {
            None => return Ok((None, 0)),
            found => found,
        },
        Value::Instance(instance) => instance.borrow().class.find_method("__call__"),
        _ => None,
    };
    match found {
        Some(method) => Ok((Some(Rc::new(method)), 1)),
        None => type_error(i, &format!("Argument to {name}() can't be called.")),
    }
}

type Parameters = Vec<(String, Option<Value>)>;

fn read_parameters(i: &mut Interpreter, value: &Value, name: &str) -> Result<Parameters> {
    let (Some(callable), skipped) = callable(i, value, name)? else {
        return Ok(Vec::new());
    };
    let names = callable.parameter_names().into_iter().skip(skipped);
    names
        .map(|name| {
            let default = callable.default_value(i, &name).transpose()?;
            Ok((name, default))
        })
        .collect()
}

fn parameters(_: &(), i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let found = read_parameters(i, &a.next(), "parameters")?;
    let describe = |(name, default): (String, Option<Value>)| {
        Object::new()
            .field("name", Value::String(name))
            .field("required", Value::Bool(default.is_none()))
            .field("default", default.unwrap_or(Value::Nil))
            .dict()
    };
    Ok(Value::list(found.into_iter().map(describe).collect()))
}

fn signature(_: &(), i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let value = a.next();
    let found = read_parameters(i, &value, "signature")?;
    let name = match &value {
        Value::Callable(callable) => callable.name().to_string(),
        Value::Class(class) => class.name.clone(),
        _ => type_name(&value),
    };
    let params: Vec<_> = found
        .into_iter()
        .map(|(name, default)| match default {
            None => name,
            Some(Value::String(text)) => format!("{name} = {text:?}"),
            Some(value) => format!("{name} = {}", i.stringify(&value)),
        })
        .collect();
    Ok(Value::String(format!("{name}({})", params.join(", "))))
}

fn call(_: &(), i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let function = a.next();
    let arguments = match a.next() {
        Value::List(list) => list.borrow().iter().map(|v| (None, v.clone())).collect(),
        Value::Dict(dict) => dict
            .borrow()
            .iter()
            .map(|(name, value)| (Some(name.clone()), value.clone()))
            .collect(),
        _ => return type_error(i, "Argument 'arguments' to call() must be a list or dict."),
    };
    i.call_with_names(function, arguments)
}

fn class(i: &Interpreter, value: Value, name: &str) -> Result<Rc<KyroClass>> {
    match value {
        Value::Class(class) => Ok(class),
        _ => type_error(i, &format!("Argument to {name}() must be a class.")),
    }
}

fn class_of(i: &Interpreter, value: &Value, name: &str) -> Result<Rc<KyroClass>> {
    match value {
        Value::Class(class) => Ok(class.clone()),
        Value::Instance(instance) => Ok(instance.borrow().class.clone()),
        _ => {
            let message = format!("Argument to {name}() must be a class or instance.");
            type_error(i, &message)
        }
    }
}

fn inherits(class: &Rc<KyroClass>, parent: &Rc<KyroClass>) -> bool {
    let mut superclasses = class.superclasses.iter();
    Rc::ptr_eq(class, parent) || superclasses.any(|class| inherits(class, parent))
}

fn class_functions(class: &KyroClass) -> BTreeMap<String, KyroFunction> {
    let mut found = BTreeMap::new();
    for superclass in class.superclasses.iter().rev() {
        found.extend(class_functions(superclass));
    }
    for name in class.class_variables.borrow().keys() {
        found.remove(name);
    }
    let own = class.methods.iter();
    found.extend(own.map(|(name, function)| (name.clone(), function.clone())));
    found
}

fn class_fields(class: &KyroClass) -> Map {
    let mut found = Map::new();
    for superclass in class.superclasses.iter().rev() {
        found.extend(class_fields(superclass));
    }
    let own = class.class_variables.borrow();
    found.extend(
        own.iter()
            .map(|(name, value)| (name.clone(), value.clone())),
    );
    found
}

fn fields(_: &(), i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    match a.next() {
        Value::Instance(instance) => Ok(Value::dict(instance.borrow().fields.clone())),
        value => class_of(i, &value, "fields").map(|class| Value::dict(class_fields(&class))),
    }
}

fn methods(_: &(), i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let value = a.next();
    let class = class_of(i, &value, "methods")?;
    let functions = class_functions(&class).into_iter();
    let functions = functions.filter(|(_, function)| !function.is_property());
    let found = functions.map(|(name, function)| {
        let function = match &value {
            Value::Instance(instance) => function.bind(instance.clone()),
            _ => function,
        };
        (name, Value::Callable(Rc::new(function)))
    });
    Ok(Value::dict(found.collect()))
}

fn has(value: &Value, name: &str) -> bool {
    match value {
        Value::Instance(instance) => {
            let instance = instance.borrow();
            matches!(name, "__class__" | "__doc__")
                || instance.fields.contains_key(name)
                || instance.class.find_member(name).is_some()
        }
        Value::Class(class) => {
            matches!(name, "__name__" | "__doc__") || class.find_member(name).is_some()
        }
        Value::Callable(_) => matches!(name, "__name__" | "__doc__"),
        _ => member_names(value).iter().any(|member| member == name),
    }
}
