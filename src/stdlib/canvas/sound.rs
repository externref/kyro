use super::super::native::{Arguments, Object, Result};
use crate::interpreter::{interpreter::Interpreter, value::Value};
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player};
use std::{cell::RefCell, io::Cursor, rc::Rc, sync::Arc};

thread_local! {
    // never closed, because waiting for its thread fails while the program ends
    static SPEAKERS: Option<&'static MixerDeviceSink> = {
        let speakers = DeviceSinkBuilder::from_default_device()
            .and_then(|builder| builder.with_error_callback(|_| ()).open_stream());
        speakers.ok().map(|speakers| &*Box::leak(Box::new(speakers)))
    };
}

struct Playing {
    player: Player,
    is_loop: bool,
}

struct Sound {
    bytes: Arc<[u8]>,
    playing: RefCell<Vec<Playing>>,
}

impl Drop for Sound {
    fn drop(&mut self) {
        // nothing could stop a loop any more, but other sounds may finish
        for sound in self.playing.take() {
            if !sound.is_loop {
                sound.player.detach();
            }
        }
    }
}

pub fn load(_: &(), i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let path = a.string(i)?;
    let bytes: std::result::Result<Arc<[u8]>, String> = std::fs::read(&path)
        .map(Into::into)
        .map_err(|e| e.to_string());
    let checked = bytes.and_then(|bytes| match Decoder::new(Cursor::new(bytes.clone())) {
        Ok(_) => Ok(bytes),
        Err(e) => Err(e.to_string()),
    });
    let bytes = checked.map_err(|e| {
        let message = format!("Failed to load '{path}': {e}.");
        i.raise_error("IOError", &message, i.current_token())
    })?;

    let sound = Rc::new(Sound {
        bytes,
        playing: RefCell::default(),
    });
    Ok(Object::new()
        .method(
            "play",
            &[
                ("volume", Some(|| Value::Number(1.0))),
                ("loop", Some(|| Value::Bool(false))),
            ],
            sound.clone(),
            play,
        )
        .method("stop", &[], sound.clone(), |sound, _, _| {
            sound.playing.borrow_mut().clear();
            Ok(Value::Nil)
        })
        .method("is_playing", &[], sound, |sound, _, _| {
            let playing = sound.playing.borrow();
            Ok(Value::Bool(playing.iter().any(|s| !s.player.empty())))
        })
        .build("Sound", Some("A sound that can be played.")))
}

fn play(sound: &Rc<Sound>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let volume = a.float(i)?;
    if volume < 0.0 {
        return Err(a.error(i, "ValueError", "zero or more"));
    }
    let is_loop = a.boolean(i)?;
    SPEAKERS.with(|speakers| {
        // a game should still work on a computer without speakers
        let Some(speakers) = speakers else {
            return;
        };
        let player = Player::connect_new(speakers.mixer());
        player.set_volume(volume);
        let source = Cursor::new(sound.bytes.clone());
        if is_loop {
            if let Ok(source) = Decoder::new_looped(source) {
                player.append(source);
            }
        } else if let Ok(source) = Decoder::new(source) {
            player.append(source);
        }
        let mut playing = sound.playing.borrow_mut();
        playing.retain(|sound| !sound.player.empty());
        playing.push(Playing { player, is_loop });
    });
    Ok(Value::Nil)
}
