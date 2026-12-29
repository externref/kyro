mod sound;
mod surface;
mod window;

use super::native::{Arguments, Object, Result};
use crate::interpreter::{interpreter::Interpreter, value::Value};
use surface::Surface;

pub const MAX_SIZE: u32 = 8192;

pub fn get_module() -> Value {
    Object::new()
        .field("__name__", Value::String("std:canvas".to_string()))
        .method(
            "open",
            &[
                ("title", None),
                ("width", None),
                ("height", None),
                ("scale", Some(|| Value::Number(1.0))),
                ("fps", Some(|| Value::Number(60.0))),
            ],
            (),
            window::open,
        )
        .method("create", &[("width", None), ("height", None)], (), create)
        .method("load", &[("path", None)], (), load)
        .method("sound", &[("path", None)], (), sound::load)
        .build(
            "canvas",
            Some("This module opens a window to draw in, reads the keyboard and mouse, and plays sounds."),
        )
}

fn create(_: &(), i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let width = a.integer(i, 1, MAX_SIZE)?;
    let height = a.integer(i, 1, MAX_SIZE)?;
    Ok(Surface::new(width, height).into_image())
}

fn load(_: &(), i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let path = a.string(i)?;
    let surface = Surface::load(&path).map_err(|e| {
        let message = format!("Failed to load '{path}': {e}.");
        i.raise_error("IOError", &message, i.current_token())
    })?;
    Ok(surface.into_image())
}
