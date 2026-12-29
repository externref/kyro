use super::native::{Object, Result};
use crate::interpreter::{interpreter::Interpreter, runtime_error::RuntimeError, value::Value};

const MAX_DEPTH: usize = 128;

pub fn get_module() -> Value {
    Object::new()
        .field("__name__", Value::String("std:json".to_string()))
        .method("parse", &[("text", None)], (), |_, i, mut a| {
            let text = a.string(i)?;
            serde_json::from_str(&text)
                .map(to_kyro)
                .map_err(|e| value_error(i, &format!("Invalid JSON: {e}.")))
        })
        .method(
            "stringify",
            &[("value", None), ("indent", Some(|| Value::Nil))],
            (),
            |_, i, mut a| {
                let value = a.next();
                let indent = match a.next() {
                    Value::Nil => None,
                    Value::Number(n) if n >= 0.0 => Some((n as usize).min(16)),
                    _ => {
                        let message = "Argument 'indent' to stringify() must be a number or nil.";
                        return Err(i.raise_error("TypeError", message, i.current_token()));
                    }
                };
                let mut text = String::new();
                write(i, &mut text, &value, indent, 0)?;
                Ok(Value::String(text))
            },
        )
        .build(
            "json",
            Some("This module converts between JSON and Kyro values."),
        )
}

fn value_error(i: &Interpreter, message: &str) -> RuntimeError {
    i.raise_error("ValueError", message, i.current_token())
}

fn to_kyro(json: serde_json::Value) -> Value {
    match json {
        serde_json::Value::Null => Value::Nil,
        serde_json::Value::Bool(value) => Value::Bool(value),
        serde_json::Value::Number(n) => Value::Number(n.as_f64().unwrap_or(f64::NAN)),
        serde_json::Value::String(text) => Value::String(text),
        serde_json::Value::Array(values) => Value::list(values.into_iter().map(to_kyro).collect()),
        serde_json::Value::Object(entries) => {
            Value::dict(entries.into_iter().map(|(k, v)| (k, to_kyro(v))).collect())
        }
    }
}

fn write(
    i: &Interpreter,
    text: &mut String,
    value: &Value,
    indent: Option<usize>,
    depth: usize,
) -> Result<()> {
    if depth > MAX_DEPTH {
        return Err(value_error(i, "The value is nested too deeply for JSON."));
    }
    match value {
        Value::Nil => text.push_str("null"),
        Value::Bool(value) => text.push_str(&value.to_string()),
        Value::Number(n) if n.is_finite() => text.push_str(&n.to_string()),
        Value::Number(n) => {
            return Err(value_error(
                i,
                &format!("JSON can't contain the number {n}."),
            ));
        }
        Value::String(string) => text.push_str(&quote(string)),
        Value::List(list) => {
            let list = list.borrow();
            write_items(
                text,
                ['[', ']'],
                indent,
                depth,
                list.iter(),
                |text, value| write(i, text, value, indent, depth + 1),
            )?;
        }
        Value::Dict(dict) => {
            let dict = dict.borrow();
            write_items(
                text,
                ['{', '}'],
                indent,
                depth,
                dict.iter(),
                |text, (key, value)| {
                    text.push_str(&quote(key));
                    text.push_str(if indent.is_some() { ": " } else { ":" });
                    write(i, text, value, indent, depth + 1)
                },
            )?;
        }
        _ => {
            let message = format!("JSON can't contain {value}, only plain values.");
            return Err(i.raise_error("TypeError", &message, i.current_token()));
        }
    }
    Ok(())
}

fn write_items<T>(
    text: &mut String,
    [open, close]: [char; 2],
    indent: Option<usize>,
    depth: usize,
    items: impl ExactSizeIterator<Item = T>,
    mut write_item: impl FnMut(&mut String, T) -> Result<()>,
) -> Result<()> {
    let new_line = |text: &mut String, depth: usize| {
        if let Some(indent) = indent {
            text.push('\n');
            text.push_str(&" ".repeat(indent * depth));
        }
    };
    let is_empty = items.len() == 0;
    text.push(open);
    for (index, item) in items.enumerate() {
        if index > 0 {
            text.push(',');
        }
        new_line(text, depth + 1);
        write_item(text, item)?;
    }
    if !is_empty {
        new_line(text, depth);
    }
    text.push(close);
    Ok(())
}

fn quote(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}
