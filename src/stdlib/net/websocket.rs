use super::{Handle, cause, done, network_error, setup_tls, spawn};
use crate::{
    interpreter::value::Value,
    stdlib::native::{Data, Object, byte_list},
};
use futures_util::{Sink, SinkExt, Stream, StreamExt};
use reqwest::header::{HeaderName, HeaderValue};
use std::{
    pin::Pin,
    rc::Rc,
    sync::{Arc, Mutex as SyncMutex},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::Mutex,
};
use tokio_tungstenite::{
    WebSocketStream, connect_async,
    tungstenite::{
        Error, Message,
        client::IntoClientRequest,
        handshake::derive_accept_key,
        protocol::{CloseFrame, Role, WebSocketConfig, frame::coding::CloseCode},
    },
};

const CLOSE_TIME: Duration = Duration::from_secs(2);
const MAX_REASON: usize = 123;

type MessageSink = Pin<Box<dyn Sink<Message, Error = Error> + Send>>;
type MessageStream = Pin<Box<dyn Stream<Item = Result<Message, Error>> + Send>>;
type CloseInfo = Arc<SyncMutex<Option<(u16, String)>>>;

struct Socket {
    sink: Mutex<MessageSink>,
    stream: Mutex<MessageStream>,
    close_info: CloseInfo,
}

pub fn accept_key(key: &[u8]) -> String {
    derive_accept_key(key)
}

pub async fn serve<S>(connection: S, max_message: usize) -> WebSocketStream<S>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let config = WebSocketConfig::default()
        .max_message_size(Some(max_message))
        .max_frame_size(Some(max_message));
    WebSocketStream::from_raw_socket(connection, Role::Server, Some(config)).await
}

pub fn add_functions(module: Object) -> Object {
    module.method(
        "websocket",
        &[("url", None), ("headers", Some(|| Value::Nil))],
        (),
        |_, i, mut a| {
            setup_tls();
            let url = a.string(i)?;
            let headers = a.pairs(i)?;
            let value_error =
                |message: String| Err(i.raise_error("ValueError", &message, i.current_token()));
            let mut request = match url.as_str().into_client_request() {
                Ok(request) => request,
                Err(e) => return value_error(format!("Invalid URL '{url}': {}.", cause(&e))),
            };
            if !matches!(request.uri().scheme_str(), Some("ws" | "wss")) {
                return value_error(format!(
                    "Invalid URL '{url}': it must start with 'ws://' or 'wss://'."
                ));
            }
            for (name, value) in headers {
                match (name.parse::<HeaderName>(), HeaderValue::from_str(&value)) {
                    (Ok(name), Ok(value)) => request.headers_mut().insert(name, value),
                    _ => return value_error(format!("Invalid header '{name}'.")),
                };
            }
            spawn(i, "websocket", async move {
                match connect_async(request).await {
                    Ok((stream, response)) => {
                        let protocol = response.headers().get("sec-websocket-protocol");
                        let protocol = protocol.and_then(|p| p.to_str().ok()).map(String::from);
                        done(|| websocket_object(stream, protocol))
                    }
                    Err(e) => Err(network_error(format!(
                        "Failed to connect to '{url}': {}.",
                        cause(&e)
                    ))),
                }
            })
        },
    )
}

pub fn websocket_object<S>(stream: WebSocketStream<S>, protocol: Option<String>) -> Value
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let close_info = CloseInfo::default();
    let (sink, stream) = stream.split();
    let socket = Socket {
        sink: Mutex::new(Box::pin(sink)),
        stream: Mutex::new(Box::pin(stream)),
        close_info: close_info.clone(),
    };
    let handle = Rc::new(Handle::new("WebSocket", socket));
    Object::new()
        .field("protocol", protocol.map_or(Value::Nil, Value::String))
        .method("close_info", &[], close_info, |info, _, _| {
            let info = info.lock().unwrap().clone();
            Ok(info.map_or(Value::Nil, |(code, reason)| {
                Value::list(vec![Value::Number(code.into()), Value::String(reason)])
            }))
        })
        .method(
            "send",
            &[("data", None)],
            handle.clone(),
            |handle, i, mut a| {
                let message = match a.data(i)? {
                    Data::Text(text) => Message::text(text),
                    Data::Bytes(bytes) => Message::binary(bytes),
                };
                handle.spawn(i, "send", |socket| async move {
                    match socket.sink.lock().await.send(message).await {
                        Ok(()) => done(|| Value::Nil),
                        Err(e) => Err(network_error(format!("Failed to send: {}.", cause(&e)))),
                    }
                })
            },
        )
        .method("receive", &[], handle.clone(), |handle, i, _| {
            handle.spawn(i, "receive", |socket| async move {
                let mut stream = socket.stream.lock().await;
                loop {
                    match stream.next().await {
                        Some(Ok(Message::Text(text))) => {
                            return done(move || Value::String(text.as_str().to_string()));
                        }
                        Some(Ok(Message::Binary(bytes))) => {
                            return done(move || byte_list(&bytes));
                        }
                        Some(Ok(Message::Close(frame))) => {
                            *socket.close_info.lock().unwrap() = Some(match frame {
                                Some(frame) => (frame.code.into(), frame.reason.to_string()),
                                None => (1005, String::new()),
                            });
                            return done(|| Value::Nil);
                        }
                        Some(Err(Error::ConnectionClosed | Error::AlreadyClosed)) | None => {
                            return done(|| Value::Nil);
                        }
                        Some(Ok(_)) => {}
                        Some(Err(e)) => {
                            let message = format!("Failed to receive: {}.", cause(&e));
                            return Err(network_error(message));
                        }
                    }
                }
            })
        })
        .method(
            "close",
            &[
                ("code", Some(|| Value::Number(1000.0))),
                ("reason", Some(|| Value::String(String::new()))),
            ],
            handle,
            |handle, i, mut a| {
                let code = CloseCode::from(a.integer(i, 1000, 4999)? as u16);
                let reason = a.string(i)?;
                let message = if !code.is_allowed() {
                    Some(format!(
                        "The code {code} can't be used to close a WebSocket."
                    ))
                } else if reason.len() > MAX_REASON {
                    Some(format!(
                        "The reason can't be longer than {MAX_REASON} bytes."
                    ))
                } else {
                    None
                };
                if let Some(message) = message {
                    return Err(i.raise_error("ValueError", &message, i.current_token()));
                }
                let reason = reason.into();
                let frame = Message::Close(Some(CloseFrame { code, reason }));
                let socket = handle.close();
                spawn(i, "close", async move {
                    if let Some(socket) = socket {
                        let close = async {
                            let _ = socket.sink.lock().await.send(frame).await;
                            let mut stream = socket.stream.lock().await;
                            while let Some(Ok(_)) = stream.next().await {}
                        };
                        let _ = tokio::time::timeout(CLOSE_TIME, close).await;
                    }
                    done(|| Value::Nil)
                })
            },
        )
        .build("WebSocket", None)
}
