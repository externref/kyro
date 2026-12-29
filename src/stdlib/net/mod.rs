mod http;
mod server;
mod socket;
mod url;
mod websocket;

use super::native::{Object, Result};
use crate::interpreter::{interpreter::Interpreter, task::Outcome, value::Value};
use std::{
    cell::{Cell, RefCell},
    future::Future,
    sync::Arc,
};
use tokio::sync::watch;

pub fn get_module() -> Value {
    let module = Object::new().field("__name__", Value::String("std:net".to_string()));
    let module = socket::add_functions(module);
    let module = websocket::add_functions(module);
    let module = http::add_functions(module);
    let module = server::add_functions(module);
    url::add_functions(module).build(
        "net",
        Some("This module contains TCP, UDP and WebSocket connections, DNS and URL functions."),
    )
}

struct Handle<T> {
    kind: &'static str,
    inner: RefCell<Option<Arc<T>>>,
    closed: watch::Sender<bool>,
}

impl<T: Send + Sync + 'static> Handle<T> {
    fn new(kind: &'static str, inner: T) -> Self {
        Self::with_signal(kind, inner, watch::Sender::new(false))
    }

    fn with_signal(kind: &'static str, inner: T, closed: watch::Sender<bool>) -> Self {
        Self {
            kind,
            inner: RefCell::new(Some(Arc::new(inner))),
            closed,
        }
    }

    fn close(&self) -> Option<Arc<T>> {
        self.closed.send_replace(true);
        self.inner.take()
    }

    fn spawn<F>(
        &self,
        i: &mut Interpreter,
        name: &str,
        work: impl FnOnce(Arc<T>) -> F,
    ) -> Result<Value>
    where
        F: Future<Output = Outcome> + Send + 'static,
    {
        let message = format!("The {} is closed.", self.kind);
        let Some(inner) = self.inner.borrow().clone() else {
            return Err(i.raise_error("NetworkError", &message, i.current_token()));
        };
        let work = work(inner);
        let closed = self.closed.subscribe();
        spawn(i, name, async move {
            tokio::select! {
                biased;
                outcome = work => outcome,
                () = wait_until_closed(closed) => Err(("NetworkError", message)),
            }
        })
    }
}

async fn wait_until_closed(mut closed: watch::Receiver<bool>) {
    if closed.wait_for(|closed| *closed).await.is_err() {
        std::future::pending::<()>().await;
    }
}

fn spawn(
    i: &mut Interpreter,
    name: &str,
    work: impl Future<Output = Outcome> + Send + 'static,
) -> Result<Value> {
    i.spawn_outside(name, work).map(Value::Task)
}

fn done(make_value: impl FnOnce() -> Value + Send + 'static) -> Outcome {
    Ok(Box::new(make_value))
}

fn network_error(message: String) -> (&'static str, String) {
    ("NetworkError", message)
}

fn cause(error: &(dyn std::error::Error + 'static)) -> String {
    let mut error = error;
    while let Some(source) = error.source() {
        error = source;
    }
    error
        .to_string()
        .replace(". (os error", " (os error")
        .trim_end_matches('.')
        .to_string()
}

#[expect(deprecated)]
fn setup_tls() {
    thread_local! {
        static IS_READY: Cell<bool> = const { Cell::new(false) };
    }
    if !IS_READY.replace(true) {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}
