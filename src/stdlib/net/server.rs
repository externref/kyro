use super::{
    Handle, done,
    http::{body_object, charset, header_map, header_pairs},
    network_error,
    socket::{address_fields, bind, local},
    spawn, websocket,
};
use crate::{
    interpreter::{interpreter::Interpreter, value::Value},
    stdlib::native::{Arguments, Object, Result},
};
use bytes::Bytes;
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::{
    Method, Request, Response, StatusCode, Version,
    body::Incoming,
    header::{self, HeaderMap, HeaderValue},
    http::request::Parts,
    server::conn::http1,
    service::service_fn,
    upgrade::OnUpgrade,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use std::{cell::RefCell, convert::Infallible, net::SocketAddr, rc::Rc, time::Duration};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::{Mutex, mpsc, oneshot, watch},
};

const MAX_WAITING: usize = 1024;
const HEADER_TIME: Duration = Duration::from_secs(30);
const CLOSE_TIME: Duration = Duration::from_secs(5);

struct Received {
    parts: Parts,
    body: Bytes,
    address: SocketAddr,
    upgrade: Option<Upgrade>,
    reply: oneshot::Sender<Reply>,
}

struct Upgrade {
    connection: OnUpgrade,
    accept_key: String,
    max_message: usize,
}

struct Answer {
    reply: RefCell<Option<oneshot::Sender<Reply>>>,
    upgrade: RefCell<Option<Upgrade>>,
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    content: Content,
}

enum Content {
    Bytes(Vec<u8>),
    File(String),
}

struct Queue {
    requests: Mutex<mpsc::Receiver<Received>>,
    connections: Mutex<mpsc::Receiver<()>>,
}

#[derive(Clone)]
struct Connections {
    requests: mpsc::Sender<Received>,
    closed: watch::Receiver<bool>,
    max_body: usize,
    _alive: mpsc::Sender<()>,
}

pub fn add_functions(module: Object) -> Object {
    module.method(
        "http_listen",
        &[
            ("port", Some(|| Value::Number(0.0))),
            ("host", Some(local)),
            ("max_body", Some(|| Value::Number(10_485_760.0))),
        ],
        (),
        |_, i, mut a| {
            let (port, host) = (a.port(i)?, a.string(i)?);
            let max_body = a.integer(i, 0, i32::MAX as u32)? as usize;
            spawn(i, "http_listen", async move {
                let (listener, address) = bind(&host, port).await?;
                let (requests, waiting) = mpsc::channel(MAX_WAITING);
                let (alive, connections) = mpsc::channel(1);
                let (signal, closed) = watch::channel(false);
                tokio::spawn(accept(
                    listener,
                    Connections {
                        requests,
                        closed,
                        max_body,
                        _alive: alive,
                    },
                ));
                let queue = Queue {
                    requests: Mutex::new(waiting),
                    connections: Mutex::new(connections),
                };
                done(move || listener_object(queue, signal, address))
            })
        },
    )
}

async fn wait_for_end(mut closed: watch::Receiver<bool>) {
    let _ = closed.wait_for(|closed| *closed).await;
}

async fn accept(listener: TcpListener, connections: Connections) {
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, address)) => {
                    tokio::spawn(serve(stream, address, connections.clone()));
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(50)).await,
            },
            () = wait_for_end(connections.closed.clone()) => return,
        }
    }
}

async fn serve(stream: TcpStream, address: SocketAddr, connections: Connections) {
    let _ = stream.set_nodelay(true);
    let closed = connections.closed.clone();
    let service = service_fn(move |request| {
        let connections = connections.clone();
        async move { Ok::<_, Infallible>(answer(request, address, connections).await) }
    });
    let connection = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(HEADER_TIME)
        .serve_connection(TokioIo::new(stream), service)
        .with_upgrades();
    let mut connection = std::pin::pin!(connection);
    tokio::select! {
        _ = connection.as_mut() => return,
        () = wait_for_end(closed) => connection.as_mut().graceful_shutdown(),
    }
    let _ = connection.await;
}

fn status_response(status: StatusCode) -> Response<Full<Bytes>> {
    let reason = status.canonical_reason().unwrap_or_default();
    let mut response = Response::new(Full::from(reason));
    *response.status_mut() = status;
    response
}

fn find_upgrade(request: &mut Request<Incoming>, max_message: usize) -> Option<Upgrade> {
    let headers = request.headers();
    let has_word = |name, word: &str| {
        let values = headers.get_all(name).iter();
        values
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(','))
            .any(|value| value.trim().eq_ignore_ascii_case(word))
    };
    let is_websocket = request.method() == Method::GET
        && request.version() == Version::HTTP_11
        && has_word(header::CONNECTION, "upgrade")
        && has_word(header::UPGRADE, "websocket")
        && has_word(header::SEC_WEBSOCKET_VERSION, "13");
    if !is_websocket {
        return None;
    }
    let key = headers.get(header::SEC_WEBSOCKET_KEY)?;
    let accept_key = websocket::accept_key(key.as_bytes());
    Some(Upgrade {
        connection: hyper::upgrade::on(request),
        accept_key,
        max_message,
    })
}

async fn answer(
    mut request: Request<Incoming>,
    address: SocketAddr,
    connections: Connections,
) -> Response<Full<Bytes>> {
    let upgrade = find_upgrade(&mut request, connections.max_body);
    let (parts, body) = request.into_parts();
    let body = match Limited::new(body, connections.max_body).collect().await {
        Ok(body) => body.to_bytes(),
        Err(e) if e.is::<LengthLimitError>() => {
            return status_response(StatusCode::PAYLOAD_TOO_LARGE);
        }
        Err(_) => return status_response(StatusCode::BAD_REQUEST),
    };

    let (reply, answered) = oneshot::channel();
    let received = Received {
        parts,
        body,
        address,
        upgrade,
        reply,
    };
    if connections.requests.send(received).await.is_err() {
        return status_response(StatusCode::SERVICE_UNAVAILABLE);
    }
    let Ok(reply) = answered.await else {
        return status_response(match *connections.closed.borrow() {
            true => StatusCode::SERVICE_UNAVAILABLE,
            false => StatusCode::INTERNAL_SERVER_ERROR,
        });
    };

    let content = match reply.content {
        Content::Bytes(bytes) => bytes,
        Content::File(path) if tokio::fs::metadata(&path).await.is_ok_and(|m| m.is_dir()) => {
            return status_response(StatusCode::NOT_FOUND);
        }
        Content::File(path) => match tokio::fs::read(path).await {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return status_response(StatusCode::NOT_FOUND);
            }
            Err(_) => return status_response(StatusCode::INTERNAL_SERVER_ERROR),
        },
    };
    let mut response = Response::new(Full::from(content));
    *response.status_mut() = reply.status;
    *response.headers_mut() = reply.headers;
    response
}

fn listener_object(queue: Queue, signal: watch::Sender<bool>, address: SocketAddr) -> Value {
    let handle = Rc::new(Handle::with_signal("server", queue, signal));
    address_fields(Object::new(), address)
        .method("accept", &[], handle.clone(), |handle, i, _| {
            handle.spawn(i, "accept", |queue| async move {
                match queue.requests.lock().await.recv().await {
                    Some(received) => done(|| request_dict(received)),
                    None => std::future::pending().await,
                }
            })
        })
        .method("close", &[], handle, |handle, i, _| {
            let queue = handle.close();
            spawn(i, "close", async move {
                if let Some(queue) = queue {
                    queue.requests.lock().await.close();
                    while let Ok(received) = queue.requests.lock().await.try_recv() {
                        drop(received);
                    }
                    let finished = async { queue.connections.lock().await.recv().await };
                    let _ = tokio::time::timeout(CLOSE_TIME, finished).await;
                }
                done(|| Value::Nil)
            })
        })
        .build("HttpListener", None)
}

fn request_dict(received: Received) -> Value {
    let Received {
        parts,
        body,
        address,
        upgrade,
        reply,
    } = received;
    let is_websocket = upgrade.is_some();
    let answer = Rc::new(Answer {
        reply: RefCell::new(Some(reply)),
        upgrade: RefCell::new(upgrade),
    });
    let target = parts.uri.path_and_query().map_or("/", |path| path.as_str());
    address_fields(Object::new(), address)
        .field("method", Value::String(parts.method.to_string()))
        .field("target", Value::String(target.to_string()))
        .field("headers", header_pairs(&parts.headers))
        .field("body", body_object(body, charset(&parts.headers)))
        .field("is_websocket", Value::Bool(is_websocket))
        .method(
            "accept_websocket",
            &[("protocol", Some(|| Value::Nil))],
            answer.clone(),
            accept_websocket,
        )
        .method(
            "respond",
            &[
                ("status", Some(|| Value::Number(200.0))),
                ("headers", Some(|| Value::Nil)),
                ("body", Some(|| Value::String(String::new()))),
                ("path", Some(|| Value::Nil)),
            ],
            answer,
            respond,
        )
        .dict()
}

fn accept_websocket(answer: &Rc<Answer>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let protocol = a.optional_string(i)?;
    let Some(upgrade) = answer.upgrade.take() else {
        let message = "This request can't be accepted as a WebSocket.";
        return Err(i.raise_error("ValueError", message, i.current_token()));
    };
    let mut headers = vec![
        ("connection".to_string(), "Upgrade".to_string()),
        ("upgrade".to_string(), "websocket".to_string()),
    ];
    headers.extend(
        protocol
            .clone()
            .map(|p| ("sec-websocket-protocol".into(), p)),
    );
    let mut headers = header_map(i, headers)?;
    let key = HeaderValue::from_str(&upgrade.accept_key).expect("base64 is valid in headers");
    headers.insert(header::SEC_WEBSOCKET_ACCEPT, key);
    let reply = Reply {
        status: StatusCode::SWITCHING_PROTOCOLS,
        headers,
        content: Content::Bytes(Vec::new()),
    };
    let sender = take_reply(answer, i)?;
    let _ = sender.send(reply);
    spawn(i, "accept_websocket", async move {
        match upgrade.connection.await {
            Ok(connection) => {
                let connection = TokioIo::new(connection);
                let stream = websocket::serve(connection, upgrade.max_message).await;
                done(move || websocket::websocket_object(stream, protocol))
            }
            Err(_) => Err(network_error("The WebSocket is closed.".to_string())),
        }
    })
}

fn take_reply(answer: &Answer, i: &Interpreter) -> Result<oneshot::Sender<Reply>> {
    answer.reply.take().ok_or_else(|| {
        let message = "This request was already answered.";
        i.raise_error("ValueError", message, i.current_token())
    })
}

fn respond(answer: &Rc<Answer>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let status = a.integer(i, 200, 599)? as u16;
    let headers = a.pairs(i)?;
    let headers = header_map(i, headers)?;
    let body = a.data(i)?.into_bytes();
    let content = match a.optional_string(i)? {
        Some(path) => Content::File(path),
        None => Content::Bytes(body),
    };
    let sent = take_reply(answer, i)?.send(Reply {
        status: StatusCode::from_u16(status).expect("a valid status"),
        headers,
        content,
    });
    Ok(Value::Bool(sent.is_ok()))
}
