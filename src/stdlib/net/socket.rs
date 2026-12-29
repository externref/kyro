use super::{Handle, cause, done, network_error, spawn};
use crate::{
    interpreter::{task::Outcome, value::Value},
    stdlib::native::{Object, byte_list},
};
use bytes::BytesMut;
use std::{io, net::SocketAddr, rc::Rc};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{
        TcpListener, TcpStream, UdpSocket,
        tcp::{OwnedReadHalf, OwnedWriteHalf},
    },
    sync::Mutex,
};

const CHUNK: usize = 65_536;
const MAX_READ: u32 = 1 << 30;
const MAX_LINE: usize = 1 << 24;

struct Tcp {
    reader: Mutex<Reader>,
    writer: Mutex<OwnedWriteHalf>,
}

struct Reader {
    half: OwnedReadHalf,
    buffer: BytesMut,
}

pub fn add_functions(module: Object) -> Object {
    module
        .method("resolve", &[("host", None)], (), |_, i, mut a| {
            let host = a.string(i)?;
            spawn(i, "resolve", async move {
                let addresses = tokio::net::lookup_host((host.as_str(), 0))
                    .await
                    .map_err(|e| {
                        network_error(format!("Failed to resolve '{host}': {}.", cause(&e)))
                    })?;
                let mut names: Vec<String> = Vec::new();
                for address in addresses {
                    let name = address.ip().to_string();
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
                done(|| Value::list(names.into_iter().map(Value::String).collect()))
            })
        })
        .method(
            "connect",
            &[("host", None), ("port", None)],
            (),
            |_, i, mut a| {
                let (host, port) = (a.string(i)?, a.port(i)?);
                spawn(i, "connect", async move {
                    match TcpStream::connect((host.as_str(), port)).await {
                        Ok(stream) => connected(stream),
                        Err(e) => Err(network_error(format!(
                            "Failed to connect to '{host}:{port}': {}.",
                            cause(&e)
                        ))),
                    }
                })
            },
        )
        .method(
            "listen",
            &[("port", Some(|| Value::Number(0.0))), ("host", Some(local))],
            (),
            |_, i, mut a| {
                let (port, host) = (a.port(i)?, a.string(i)?);
                spawn(i, "listen", async move {
                    let (listener, address) = bind(&host, port).await?;
                    done(move || listener_object(listener, address))
                })
            },
        )
        .method(
            "udp",
            &[
                ("port", Some(|| Value::Number(0.0))),
                ("host", Some(|| Value::String("0.0.0.0".to_string()))),
            ],
            (),
            |_, i, mut a| {
                let (port, host) = (a.port(i)?, a.string(i)?);
                spawn(i, "udp", async move {
                    let bound = async {
                        let socket = UdpSocket::bind((host.as_str(), port)).await?;
                        let address = socket.local_addr()?;
                        Ok((socket, address))
                    };
                    let (socket, address) = bound.await.map_err(|e| bind_error(&host, port, &e))?;
                    done(move || udp_object(socket, address))
                })
            },
        )
}

pub fn local() -> Value {
    Value::String("127.0.0.1".to_string())
}

fn bind_error(host: &str, port: u16, error: &io::Error) -> (&'static str, String) {
    network_error(format!(
        "Failed to listen on '{host}:{port}': {}.",
        cause(error)
    ))
}

pub async fn bind(
    host: &str,
    port: u16,
) -> Result<(TcpListener, SocketAddr), (&'static str, String)> {
    let bound = async {
        let listener = TcpListener::bind((host, port)).await?;
        let address = listener.local_addr()?;
        Ok((listener, address))
    };
    bound.await.map_err(|e| bind_error(host, port, &e))
}

pub fn address_fields(object: Object, address: SocketAddr) -> Object {
    object
        .field("host", Value::String(address.ip().to_string()))
        .field("port", Value::Number(address.port().into()))
}

fn connected(stream: TcpStream) -> Outcome {
    let setup = || {
        stream.set_nodelay(true)?;
        stream.peer_addr()
    };
    let address = setup().map_err(|e| failed("connect", &e))?;
    done(move || stream_object(stream, address))
}

fn failed(action: &str, error: &io::Error) -> (&'static str, String) {
    network_error(format!("Failed to {action}: {}.", cause(error)))
}

fn text(bytes: &[u8]) -> Outcome {
    let text = String::from_utf8_lossy(bytes).into_owned();
    done(|| Value::String(text))
}

fn nil() -> Outcome {
    done(|| Value::Nil)
}

fn text_end(buffer: &[u8], max: usize) -> usize {
    let part = &buffer[..buffer.len().min(max.max(4))];
    match std::str::from_utf8(part) {
        Err(e) if e.error_len().is_none() => e.valid_up_to(),
        _ => part.len(),
    }
}

impl Reader {
    async fn fill(&mut self) -> Result<bool, (&'static str, String)> {
        self.buffer.reserve(CHUNK);
        let count = self.half.read_buf(&mut self.buffer).await;
        count.map(|n| n > 0).map_err(|e| failed("read", &e))
    }

    async fn read(&mut self, max: usize) -> Outcome {
        loop {
            let end = text_end(&self.buffer, max);
            if end > 0 {
                return text(&self.buffer.split_to(end));
            }
            if !self.fill().await? {
                return match self.buffer.is_empty() {
                    true => nil(),
                    false => text(&self.buffer.split()),
                };
            }
        }
    }

    async fn read_line(&mut self) -> Outcome {
        let mut searched = 0;
        loop {
            let found = self.buffer[searched..].iter().position(|&b| b == b'\n');
            if let Some(index) = found {
                let line = self.buffer.split_to(searched + index + 1);
                let line = &line[..line.len() - 1];
                return text(line.strip_suffix(b"\r").unwrap_or(line));
            }
            searched = self.buffer.len();
            if searched > MAX_LINE {
                return Err(network_error("The line is longer than 16 MB.".to_string()));
            }
            if !self.fill().await? {
                return match self.buffer.is_empty() {
                    true => nil(),
                    false => text(&self.buffer.split()),
                };
            }
        }
    }

    async fn read_all(&mut self) -> Outcome {
        while self.fill().await? {}
        text(&self.buffer.split())
    }

    async fn read_bytes(&mut self, max: usize) -> Outcome {
        if self.buffer.is_empty() && !self.fill().await? {
            return nil();
        }
        let bytes = self.buffer.split_to(self.buffer.len().min(max));
        done(move || byte_list(&bytes))
    }

    async fn read_exactly(&mut self, count: usize) -> Outcome {
        while self.buffer.len() < count {
            if !self.fill().await? {
                let message = format!(
                    "The connection ended after {} of {count} bytes.",
                    self.buffer.len()
                );
                return Err(network_error(message));
            }
        }
        let bytes = self.buffer.split_to(count);
        done(move || byte_list(&bytes))
    }
}

fn stream_object(stream: TcpStream, address: SocketAddr) -> Value {
    let (half, writer) = stream.into_split();
    let tcp = Tcp {
        reader: Mutex::new(Reader {
            half,
            buffer: BytesMut::new(),
        }),
        writer: Mutex::new(writer),
    };
    let handle = Rc::new(Handle::new("connection", tcp));
    address_fields(Object::new(), address)
        .method(
            "read",
            &[("max", Some(|| Value::Number(CHUNK as f64)))],
            handle.clone(),
            |handle, i, mut a| {
                let max = a.integer(i, 1, MAX_READ)? as usize;
                handle.spawn(i, "read", |tcp| async move {
                    tcp.reader.lock().await.read(max).await
                })
            },
        )
        .method("read_line", &[], handle.clone(), |handle, i, _| {
            handle.spawn(i, "read_line", |tcp| async move {
                tcp.reader.lock().await.read_line().await
            })
        })
        .method("read_all", &[], handle.clone(), |handle, i, _| {
            handle.spawn(i, "read_all", |tcp| async move {
                tcp.reader.lock().await.read_all().await
            })
        })
        .method(
            "read_bytes",
            &[("max", Some(|| Value::Number(CHUNK as f64)))],
            handle.clone(),
            |handle, i, mut a| {
                let max = a.integer(i, 1, MAX_READ)? as usize;
                handle.spawn(i, "read_bytes", |tcp| async move {
                    tcp.reader.lock().await.read_bytes(max).await
                })
            },
        )
        .method(
            "read_exactly",
            &[("count", None)],
            handle.clone(),
            |handle, i, mut a| {
                let count = a.integer(i, 0, MAX_READ)? as usize;
                handle.spawn(i, "read_exactly", |tcp| async move {
                    tcp.reader.lock().await.read_exactly(count).await
                })
            },
        )
        .method(
            "write",
            &[("data", None)],
            handle.clone(),
            |handle, i, mut a| {
                let data = a.data(i)?.into_bytes();
                handle.spawn(i, "write", |tcp| async move {
                    let written = tcp.writer.lock().await.write_all(&data).await;
                    written.map_err(|e| failed("write", &e))?;
                    nil()
                })
            },
        )
        .method("finish", &[], handle.clone(), |handle, i, _| {
            handle.spawn(i, "finish", |tcp| async move {
                let finished = tcp.writer.lock().await.shutdown().await;
                finished.map_err(|e| failed("finish", &e))?;
                nil()
            })
        })
        .method("close", &[], handle, |handle, _, _| {
            handle.close();
            Ok(Value::Nil)
        })
        .build("TcpStream", None)
}

fn listener_object(listener: TcpListener, address: SocketAddr) -> Value {
    let handle = Rc::new(Handle::new("listener", listener));
    address_fields(Object::new(), address)
        .method("accept", &[], handle.clone(), |handle, i, _| {
            handle.spawn(i, "accept", |listener| async move {
                match listener.accept().await {
                    Ok((stream, _)) => connected(stream),
                    Err(e) => Err(failed("accept a connection", &e)),
                }
            })
        })
        .method("close", &[], handle, |handle, _, _| {
            handle.close();
            Ok(Value::Nil)
        })
        .build("TcpListener", None)
}

async fn receive(socket: &UdpSocket) -> Result<(Vec<u8>, SocketAddr), (&'static str, String)> {
    let mut buffer = vec![0; CHUNK];
    loop {
        match socket.recv_from(&mut buffer).await {
            Ok((count, address)) => {
                buffer.truncate(count);
                return Ok((buffer, address));
            }
            Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
            Err(e) => return Err(failed("receive", &e)),
        }
    }
}

fn udp_object(socket: UdpSocket, address: SocketAddr) -> Value {
    let handle = Rc::new(Handle::new("socket", socket));
    address_fields(Object::new(), address)
        .method(
            "send",
            &[("data", None), ("host", None), ("port", None)],
            handle.clone(),
            |handle, i, mut a| {
                let data = a.data(i)?.into_bytes();
                let (host, port) = (a.string(i)?, a.port(i)?);
                handle.spawn(i, "send", |socket| async move {
                    let sent = async {
                        let is_v4 = socket.local_addr()?.is_ipv4();
                        let mut addresses = tokio::net::lookup_host((host.as_str(), port)).await?;
                        let address = addresses
                            .find(|address| address.is_ipv4() == is_v4)
                            .ok_or_else(|| io::Error::other("no suitable address found"))?;
                        socket.send_to(&data, address).await
                    };
                    sent.await
                        .map_err(|e| failed(&format!("send to '{host}:{port}'"), &e))?;
                    nil()
                })
            },
        )
        .method("receive", &[], handle.clone(), |handle, i, _| {
            handle.spawn(i, "receive", |socket| async move {
                let (bytes, address) = receive(&socket).await?;
                done(move || {
                    let data = String::from_utf8_lossy(&bytes).into_owned();
                    address_fields(Object::new().field("data", Value::String(data)), address).dict()
                })
            })
        })
        .method("receive_bytes", &[], handle.clone(), |handle, i, _| {
            handle.spawn(i, "receive_bytes", |socket| async move {
                let (bytes, address) = receive(&socket).await?;
                done(move || {
                    address_fields(Object::new().field("data", byte_list(&bytes)), address).dict()
                })
            })
        })
        .method("close", &[], handle, |handle, _, _| {
            handle.close();
            Ok(Value::Nil)
        })
        .build("UdpSocket", None)
}
