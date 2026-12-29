use super::{
    super::native::{Arguments, Object, Result},
    MAX_SIZE,
    surface::Surface,
};
use crate::interpreter::{interpreter::Interpreter, value::Value};
use minifb::{InputCallback, Key, MouseButton, MouseMode, WindowOptions};
use std::{
    cell::RefCell,
    collections::HashSet,
    rc::Rc,
    thread::sleep,
    time::{Duration, Instant},
};

#[rustfmt::skip]
const KEYS: &[(Key, &str)] = &[
    (Key::A, "a"), (Key::B, "b"), (Key::C, "c"), (Key::D, "d"), (Key::E, "e"), (Key::F, "f"),
    (Key::G, "g"), (Key::H, "h"), (Key::I, "i"), (Key::J, "j"), (Key::K, "k"), (Key::L, "l"),
    (Key::M, "m"), (Key::N, "n"), (Key::O, "o"), (Key::P, "p"), (Key::Q, "q"), (Key::R, "r"),
    (Key::S, "s"), (Key::T, "t"), (Key::U, "u"), (Key::V, "v"), (Key::W, "w"), (Key::X, "x"),
    (Key::Y, "y"), (Key::Z, "z"),
    (Key::Key0, "0"), (Key::Key1, "1"), (Key::Key2, "2"), (Key::Key3, "3"), (Key::Key4, "4"),
    (Key::Key5, "5"), (Key::Key6, "6"), (Key::Key7, "7"), (Key::Key8, "8"), (Key::Key9, "9"),
    (Key::NumPad0, "0"), (Key::NumPad1, "1"), (Key::NumPad2, "2"), (Key::NumPad3, "3"),
    (Key::NumPad4, "4"), (Key::NumPad5, "5"), (Key::NumPad6, "6"), (Key::NumPad7, "7"),
    (Key::NumPad8, "8"), (Key::NumPad9, "9"),
    (Key::F1, "f1"), (Key::F2, "f2"), (Key::F3, "f3"), (Key::F4, "f4"), (Key::F5, "f5"),
    (Key::F6, "f6"), (Key::F7, "f7"), (Key::F8, "f8"), (Key::F9, "f9"), (Key::F10, "f10"),
    (Key::F11, "f11"), (Key::F12, "f12"),
    (Key::Left, "left"), (Key::Right, "right"), (Key::Up, "up"), (Key::Down, "down"),
    (Key::Space, "space"), (Key::Enter, "enter"), (Key::NumPadEnter, "enter"),
    (Key::Escape, "escape"), (Key::Tab, "tab"), (Key::Backspace, "backspace"),
    (Key::Delete, "delete"), (Key::Insert, "insert"), (Key::Home, "home"), (Key::End, "end"),
    (Key::PageUp, "page_up"), (Key::PageDown, "page_down"),
    (Key::LeftShift, "shift"), (Key::RightShift, "shift"),
    (Key::LeftCtrl, "ctrl"), (Key::RightCtrl, "ctrl"),
    (Key::LeftAlt, "alt"), (Key::RightAlt, "alt"),
    (Key::Minus, "-"), (Key::NumPadMinus, "-"), (Key::NumPadPlus, "+"),
    (Key::NumPadAsterisk, "*"), (Key::Slash, "/"), (Key::NumPadSlash, "/"),
    (Key::Period, "."), (Key::NumPadDot, "."), (Key::Comma, ","), (Key::Equal, "="),
    (Key::Semicolon, ";"), (Key::Apostrophe, "'"), (Key::Backquote, "`"),
    (Key::Backslash, "\\"), (Key::LeftBracket, "["), (Key::RightBracket, "]"),
];

const BUTTONS: &[(MouseButton, &str)] = &[
    (MouseButton::Left, "mouse_left"),
    (MouseButton::Right, "mouse_right"),
    (MouseButton::Middle, "mouse_middle"),
];

struct Typed(Rc<RefCell<String>>);

impl InputCallback for Typed {
    fn add_char(&mut self, code: u32) {
        let letter = char::from_u32(code).filter(|letter| !letter.is_control());
        self.0.borrow_mut().extend(letter);
    }
}

struct Window {
    surface: Rc<Surface>,
    screen: RefCell<Option<minifb::Window>>,
    scale: u32,
    frame: Duration,
    state: RefCell<State>,
    typing: Rc<RefCell<String>>,
}

struct State {
    buffer: Vec<u32>,
    down: HashSet<&'static str>,
    pressed: HashSet<&'static str>,
    typed: String,
    mouse: (f32, f32),
    scroll: f32,
    updated: Option<Instant>,
    next_frame: Instant,
    delta: Duration,
}

pub fn open(_: &(), i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let title = a.string(i)?;
    let (width, height) = (a.integer(i, 1, MAX_SIZE)?, a.integer(i, 1, MAX_SIZE)?);
    let scale = a.integer(i, 1, MAX_SIZE / width.max(height))?;
    let fps = a.integer(i, 1, 1000)?;

    let (columns, rows) = ((width * scale) as usize, (height * scale) as usize);
    let mut screen =
        minifb::Window::new(&title, columns, rows, WindowOptions::default()).map_err(|e| {
            let message = format!("Failed to open a window: {e}.");
            i.raise_error("IOError", &message, i.current_token())
        })?;
    // update() waits by itself, because the timer of minifb isn't exact on Windows
    screen.set_target_fps(0);
    let typing = Rc::new(RefCell::new(String::new()));
    screen.set_input_callback(Box::new(Typed(typing.clone())));

    let surface = Surface::new(width, height);
    let window = Rc::new(Window {
        surface: surface.clone(),
        screen: RefCell::new(Some(screen)),
        scale,
        frame: Duration::from_secs(1) / fps,
        state: RefCell::new(State {
            buffer: vec![0; columns * rows],
            down: HashSet::new(),
            pressed: HashSet::new(),
            typed: String::new(),
            mouse: (0.0, 0.0),
            scroll: 0.0,
            updated: None,
            next_frame: Instant::now(),
            delta: Duration::ZERO,
        }),
        typing,
    });
    Ok(add_methods(surface.methods(), window).build("Window", Some("A window to draw in.")))
}

fn add_methods(object: Object, window: Rc<Window>) -> Object {
    object
        .method("update", &[], window.clone(), |window, i, _| {
            window.update().map(Value::Bool).map_err(|e| {
                let message = format!("Failed to update the window: {e}.");
                i.raise_error("IOError", &message, i.current_token())
            })
        })
        .method("delta", &[], window.clone(), |window, _, _| {
            Ok(Value::Number(window.state.borrow().delta.as_secs_f64()))
        })
        .method(
            "is_down",
            &[("key", None)],
            window.clone(),
            |window, i, mut a| {
                let key = key_name(i, &mut a)?;
                Ok(Value::Bool(window.state.borrow().down.contains(key)))
            },
        )
        .method(
            "was_pressed",
            &[("key", None)],
            window.clone(),
            |window, i, mut a| {
                let key = key_name(i, &mut a)?;
                Ok(Value::Bool(window.state.borrow().pressed.contains(key)))
            },
        )
        .method("mouse", &[], window.clone(), |window, _, _| {
            let state = window.state.borrow();
            Ok(Object::new()
                .field("x", Value::Number(state.mouse.0.into()))
                .field("y", Value::Number(state.mouse.1.into()))
                .field("scroll", Value::Number(state.scroll.into()))
                .dict())
        })
        .method("typed", &[], window.clone(), |window, _, _| {
            Ok(Value::String(window.state.borrow().typed.clone()))
        })
        .method(
            "set_title",
            &[("title", None)],
            window.clone(),
            |window, i, mut a| {
                let title = a.string(i)?;
                if let Some(screen) = window.screen.borrow_mut().as_mut() {
                    screen.set_title(&title);
                }
                Ok(Value::Nil)
            },
        )
        .method("close", &[], window, |window, _, _| {
            window.screen.take();
            Ok(Value::Nil)
        })
}

fn key_name(i: &Interpreter, a: &mut Arguments) -> Result<&'static str> {
    let key = a.string(i)?.to_lowercase();
    let buttons = BUTTONS.iter().map(|(_, name)| *name);
    let mut names = KEYS.iter().map(|(_, name)| *name).chain(buttons);
    names.find(|name| *name == key).ok_or_else(|| {
        let expected = "the name of a key, such as \"a\", \"left\", \"space\" or \"mouse_left\"";
        a.error(i, "ValueError", expected)
    })
}

impl Window {
    fn update(&self) -> std::result::Result<bool, minifb::Error> {
        let mut slot = self.screen.borrow_mut();
        let Some(screen) = slot.as_mut() else {
            return Ok(false);
        };
        let mut state = self.state.borrow_mut();
        let state = &mut *state;

        let now = Instant::now();
        if state.next_frame > now {
            sleep(state.next_frame - now);
        }
        // after a slow frame, the next ones don't have to catch up
        state.next_frame = (state.next_frame + self.frame).max(Instant::now());

        let (width, height) = self.surface.size();
        let (width, height) = (width * self.scale, height * self.scale);
        self.surface.copy_to(&mut state.buffer, self.scale as usize);
        screen.update_with_buffer(&state.buffer, width as usize, height as usize)?;
        if !screen.is_open() {
            slot.take();
            return Ok(false);
        }

        // Windows doesn't tell a window about keys that are released in another one
        let mut down = HashSet::new();
        if screen.is_active() {
            let keys = screen.get_keys();
            let names = KEYS.iter().filter(|(key, _)| keys.contains(key));
            down.extend(names.map(|(_, name)| *name));
            let buttons = BUTTONS
                .iter()
                .filter(|(button, _)| screen.get_mouse_down(*button));
            down.extend(buttons.map(|(_, name)| *name));
        }
        state.pressed = down.difference(&state.down).copied().collect();
        state.down = down;
        state.typed = self.typing.take();
        state.scroll = screen.get_scroll_wheel().map_or(0.0, |(_, y)| y);
        if let Some((x, y)) = screen.get_unscaled_mouse_pos(MouseMode::Clamp) {
            let scale = self.scale as f32;
            state.mouse = ((x / scale).floor(), (y / scale).floor());
        }

        let now = Instant::now();
        state.delta = state.updated.map_or(self.frame, |updated| now - updated);
        state.updated = Some(now);
        Ok(true)
    }
}
