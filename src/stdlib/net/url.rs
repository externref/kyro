use crate::{
    interpreter::value::Value,
    stdlib::native::{Object, pair_list},
};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use reqwest::Url;

const RESERVED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

pub fn add_functions(module: Object) -> Object {
    module
        .method(
            "parse_url",
            &[
                ("url", None),
                ("base", Some(|| Value::Nil)),
                ("params", Some(|| Value::Nil)),
            ],
            (),
            |_, i, mut a| {
                let (url, base) = (a.string(i)?, a.optional_string(i)?);
                let params = a.pairs(i)?;
                let parsed = match base {
                    Some(base) => Url::parse(&base).and_then(|base| base.join(&url)),
                    None => Url::parse(&url),
                };
                match parsed {
                    Ok(mut url) => {
                        if !params.is_empty() {
                            url.query_pairs_mut().extend_pairs(params);
                        }
                        Ok(url_dict(&url))
                    }
                    Err(e) => {
                        let message = format!("Invalid URL '{url}': {e}.");
                        Err(i.raise_error("ValueError", &message, i.current_token()))
                    }
                }
            },
        )
        .method("encode", &[("text", None)], (), |_, i, mut a| {
            let text = a.string(i)?;
            let encoded = utf8_percent_encode(&text, RESERVED).to_string();
            Ok(Value::String(encoded))
        })
        .method("decode", &[("text", None)], (), |_, i, mut a| {
            let text = a.string(i)?;
            let decoded = percent_decode_str(&text).decode_utf8_lossy().into_owned();
            Ok(Value::String(decoded))
        })
        .method("encode_query", &[("params", None)], (), |_, i, mut a| {
            let mut url = Url::parse("http://localhost").expect("a valid URL");
            url.query_pairs_mut().extend_pairs(a.pairs(i)?);
            Ok(Value::String(url.query().unwrap_or_default().to_string()))
        })
        .method("decode_query", &[("text", None)], (), |_, i, mut a| {
            let text = a.string(i)?;
            let mut url = Url::parse("http://localhost").expect("a valid URL");
            url.set_query(Some(text.strip_prefix('?').unwrap_or(&text)));
            Ok(query_pairs(&url))
        })
}

fn query_pairs(url: &Url) -> Value {
    let pairs: Vec<_> = url.query_pairs().collect();
    pair_list(pairs.iter().map(|(k, v)| (k.as_ref(), v.to_string())))
}

fn url_dict(url: &Url) -> Value {
    let text = |text: &str| Value::String(text.to_string());
    let optional = |value: Option<&str>| value.map_or(Value::Nil, text);
    let port = url.port_or_known_default();
    Object::new()
        .field("href", text(url.as_str()))
        .field("scheme", text(url.scheme()))
        .field("username", text(url.username()))
        .field("password", optional(url.password()))
        .field("host", optional(url.host_str()))
        .field("port", port.map_or(Value::Nil, |n| Value::Number(n.into())))
        .field("path", text(url.path()))
        .field("query", optional(url.query()))
        .field("params", query_pairs(url))
        .field("fragment", optional(url.fragment()))
        .dict()
}
