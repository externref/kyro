use super::{cause, done, network_error, setup_tls, spawn};
use crate::{
    interpreter::{interpreter::Interpreter, task::Outcome, value::Value},
    stdlib::native::{Arguments, Object, Pairs, Result, byte_list, pair_list},
};
use bytes::Bytes;
use encoding_rs::{Encoding, UTF_8};
use reqwest::{
    Client, Method, Proxy, RequestBuilder, Response, Url,
    header::{CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue},
    multipart::Form,
    redirect::Policy,
};
use std::{future::Future, path::PathBuf, rc::Rc, time::Duration};
use tokio::io::AsyncWriteExt;

const USER_AGENT: &str = concat!("kyro/", include_str!("../../.version"));

type Failure = (&'static str, String);

pub fn add_functions(module: Object) -> Object {
    module.method(
        "http_client",
        &[
            ("redirects", Some(|| Value::Number(10.0))),
            ("cookies", Some(|| Value::Bool(true))),
            ("verify", Some(|| Value::Bool(true))),
            ("proxy", Some(|| Value::Nil)),
        ],
        (),
        |_, i, mut a| {
            setup_tls();
            let redirects = match a.integer(i, 0, 100)? {
                0 => Policy::none(),
                count => Policy::limited(count as usize),
            };
            let mut builder = Client::builder()
                .user_agent(USER_AGENT.trim())
                .redirect(redirects)
                .cookie_store(a.boolean(i)?)
                .tls_danger_accept_invalid_certs(!a.boolean(i)?);
            if let Some(proxy) = a.optional_string(i)? {
                match Proxy::all(&proxy) {
                    Ok(proxy) => builder = builder.proxy(proxy),
                    Err(e) => {
                        let message = format!("Invalid proxy '{proxy}': {}.", cause(&e));
                        return Err(value_error(i, &message));
                    }
                }
            }
            match builder.build() {
                Ok(client) => Ok(client_object(client)),
                Err(e) => {
                    let message = format!("Failed to create the client: {}.", cause(&e));
                    Err(i.raise_error("NetworkError", &message, i.current_token()))
                }
            }
        },
    )
}

fn value_error(i: &Interpreter, message: &str) -> crate::interpreter::runtime_error::RuntimeError {
    i.raise_error("ValueError", message, i.current_token())
}

fn client_object(client: Client) -> Value {
    Object::new()
        .method(
            "send",
            &[
                ("method", None),
                ("url", None),
                ("headers", Some(|| Value::Nil)),
                ("body", Some(|| Value::Nil)),
                ("form", Some(|| Value::Nil)),
                ("files", Some(|| Value::Nil)),
                ("username", Some(|| Value::Nil)),
                ("password", Some(|| Value::Nil)),
                ("timeout", Some(|| Value::Number(30_000.0))),
                ("path", Some(|| Value::Nil)),
            ],
            client,
            send,
        )
        .build("HttpClient", None)
}

pub fn header_map(i: &Interpreter, pairs: Pairs) -> Result<HeaderMap> {
    let mut headers = HeaderMap::new();
    for (name, value) in pairs {
        match (name.parse::<HeaderName>(), HeaderValue::from_str(&value)) {
            (Ok(name), Ok(value)) => headers.append(name, value),
            _ => return Err(value_error(i, &format!("Invalid header '{name}'."))),
        };
    }
    Ok(headers)
}

pub fn header_pairs(headers: &HeaderMap) -> Value {
    pair_list(headers.iter().map(|(name, value)| {
        let value = String::from_utf8_lossy(value.as_bytes()).into_owned();
        (name.as_str(), value)
    }))
}

fn send(client: &Client, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let method = a.string(i)?.to_uppercase();
    let Ok(method) = Method::from_bytes(method.as_bytes()) else {
        return Err(value_error(i, &format!("Invalid HTTP method '{method}'.")));
    };
    let text = a.string(i)?;
    let url = match Url::parse(&text) {
        Ok(url) if matches!(url.scheme(), "http" | "https") => url,
        Ok(_) => {
            let message =
                format!("Invalid URL '{text}': it must start with 'http://' or 'https://'.");
            return Err(value_error(i, &message));
        }
        Err(e) => return Err(value_error(i, &format!("Invalid URL '{text}': {e}."))),
    };
    let host = url.host_str().unwrap_or_default().to_string();
    let headers = a.pairs(i)?;
    let mut request = client.request(method, url).headers(header_map(i, headers)?);
    if let Some(body) = a.optional_data(i)? {
        request = request.body(body.into_bytes());
    }
    let (form, files) = (a.pairs(i)?, a.pairs(i)?);
    let (username, password) = (a.optional_string(i)?, a.optional_string(i)?);
    if let Some(username) = username {
        request = request.basic_auth(username, password);
    }
    let timeout = a.milliseconds(i)?;
    let path = a.optional_string(i)?;

    spawn(i, "http", async move {
        match path {
            Some(path) => {
                let start = start(request, form, files, &host);
                let response = limit(timeout, &host, start).await?;
                if !response.status().is_success() {
                    return limit(timeout, &host, finish(response, &host)).await;
                }
                download(response, &host, path, timeout).await
            }
            None => {
                let work = async {
                    let response = start(request, form, files, &host).await?;
                    finish(response, &host).await
                };
                limit(timeout, &host, work).await
            }
        }
    })
}

async fn limit<T>(
    ms: Option<f64>,
    host: &str,
    work: impl Future<Output = Result<T, Failure>>,
) -> Result<T, Failure> {
    let Some(ms) = ms else { return work.await };
    let duration = Duration::try_from_secs_f64(ms / 1000.0).unwrap_or(Duration::MAX);
    match tokio::time::timeout(duration, work).await {
        Ok(result) => result,
        Err(_) => {
            let message = format!("No complete response from '{host}' after {ms} ms.");
            Err(("TimeoutError", message))
        }
    }
}

fn request_error(host: &str, error: &reqwest::Error) -> Failure {
    if error.is_redirect() {
        return network_error(format!("Too many redirects from '{host}'."));
    }
    network_error(format!("Request to '{host}' failed: {}.", cause(error)))
}

async fn start(
    mut request: RequestBuilder,
    form: Pairs,
    files: Pairs,
    host: &str,
) -> Result<Response, Failure> {
    if !files.is_empty() {
        let mut parts = Form::new();
        for (name, value) in form {
            parts = parts.text(name, value);
        }
        for (name, path) in files {
            parts = parts.file(name, &path).await.map_err(|e| {
                let message = format!("Failed to read file '{path}': {}.", cause(&e));
                ("IOError", message)
            })?;
        }
        request = request.multipart(parts);
    }
    let response = request.send().await;
    response.map_err(|e| request_error(host, &e))
}

fn response_fields(
    response: &Response,
) -> (impl FnOnce() -> Object + Send + 'static, Option<String>) {
    let status = response.status();
    let url = response.url().to_string();
    let headers = response.headers().clone();
    let charset = charset(&headers);
    let fields = move || {
        Object::new()
            .field("status", Value::Number(status.as_u16().into()))
            .field(
                "reason",
                Value::String(status.canonical_reason().unwrap_or_default().to_string()),
            )
            .field("url", Value::String(url))
            .field("headers", header_pairs(&headers))
    };
    (fields, charset)
}

async fn finish(response: Response, host: &str) -> Outcome {
    let (fields, charset) = response_fields(&response);
    let body = response.bytes().await;
    let body = body.map_err(|e| request_error(host, &e))?;
    done(move || fields().field("body", body_object(body, charset)).dict())
}

struct Unfinished(PathBuf);

impl Drop for Unfinished {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

async fn download(
    mut response: Response,
    host: &str,
    path: String,
    timeout: Option<f64>,
) -> Outcome {
    let (fields, _) = response_fields(&response);
    let failed = |e: std::io::Error| {
        let message = format!("Failed to write file '{path}': {}.", cause(&e));
        ("IOError", message)
    };

    let part = PathBuf::from(format!("{path}.{}.part", std::process::id()));
    let mut file = tokio::fs::File::create(&part).await.map_err(failed)?;
    let unfinished = Unfinished(part);
    let mut size = 0;
    loop {
        let chunk = async {
            let chunk = response.chunk().await;
            chunk.map_err(|e| request_error(host, &e))
        };
        let Some(chunk) = limit(timeout, host, chunk).await? else {
            break;
        };
        size += chunk.len();
        file.write_all(&chunk).await.map_err(failed)?;
    }
    file.flush().await.map_err(failed)?;
    drop(file.into_std().await);
    let renamed = tokio::fs::rename(&unfinished.0, &path).await;
    renamed.map_err(failed)?;

    done(move || {
        let body = body_object(Bytes::new(), None);
        fields()
            .field("body", body)
            .field("path", Value::String(path))
            .field("size", Value::Number(size as f64))
            .dict()
    })
}

pub fn charset(headers: &HeaderMap) -> Option<String> {
    let content_type = headers.get(CONTENT_TYPE)?.to_str().ok()?;
    content_type.split(';').skip(1).find_map(|parameter| {
        let (name, value) = parameter.split_once('=')?;
        let is_charset = name.trim().eq_ignore_ascii_case("charset");
        is_charset.then(|| value.trim().trim_matches('"').to_string())
    })
}

pub fn body_object(bytes: Bytes, charset: Option<String>) -> Value {
    let size = bytes.len() as f64;
    let body = Rc::new((bytes, charset));
    Object::new()
        .field("size", Value::Number(size))
        .method("text", &[], body.clone(), |body, _, _| {
            let (bytes, charset) = body.as_ref();
            let encoding = charset
                .as_ref()
                .and_then(|label| Encoding::for_label(label.as_bytes()))
                .unwrap_or(UTF_8);
            Ok(Value::String(encoding.decode(bytes).0.into_owned()))
        })
        .method("bytes", &[], body, |body, _, _| Ok(byte_list(&body.0)))
        .build("Body", None)
}
