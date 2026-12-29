---
title: net
---

This module contains TCP, UDP and WebSocket connections, DNS and URL functions. For web requests and servers, use [`lib:http`](../lib/http.md).

**Include using**

```kyro
var net = use("std:net");
```

Everything that waits returns a `Task`, so `await` it. Other tasks run in the meantime. To limit the time, use [`timeout()`](./task.md#timeout) of `std:task`.

* Functions that send data accept a string or a list of bytes (numbers from 0 to 255).
* Problems with the connection throw `NetworkError`. Closing something also ends the tasks waiting for it with `NetworkError`.

---

## TCP

### connect

```kyro
connect(host, port)
```

Opens a connection. The result is a [`TcpStream`](#tcpstream).

```kyro
var net = use("std:net");

var socket = await net.connect("example.com", 80);
await socket.write("GET / HTTP/1.0\r\nHost: example.com\r\n\r\n");
echo await socket.read_line(); // HTTP/1.0 200 OK
socket.close();
```

### listen

```kyro
listen(port = 0, host = "127.0.0.1")
```

Waits for connections from other programs. Port `0` picks a free port. The default host only accepts connections from this computer; use `"0.0.0.0"` to accept them from the network. The result is a [`TcpListener`](#tcplistener).

```kyro
var net = use("std:net");

async fn greet(peer) {
    var name = await peer.read_line();
    await peer.write("hello ${name}\n");
    peer.close();
}

var listener = await net.listen(4000);
while (true) {
    greet(await listener.accept());
}
```

### TcpStream

| Member | Description |
| :--- | :--- |
| `host`, `port` | The address of the other side |
| `read(max = 65536)` | The next text that arrives, up to `max` bytes, or `nil` at the end |
| `read_line()` | The next line without its line break, or `nil` at the end |
| `read_all()` | All text until the other side is finished |
| `read_bytes(max = 65536)` | Like `read()`, but gives a list of bytes |
| `read_exactly(count)` | A list of exactly `count` bytes. Throws `NetworkError` if the connection ends earlier |
| `write(data)` | Sends data |
| `finish()` | Tells the other side that no more data follows. Reading still works |
| `close()` | Closes the connection right away, without a task |

TCP is a stream: one `write()` can arrive in several parts, or several in one. Use `read_line()` or `read_exactly()` to separate messages.

### TcpListener

| Member | Description |
| :--- | :--- |
| `host`, `port` | The address it listens on |
| `accept()` | Waits for the next connection and gives its `TcpStream` |
| `close()` | Stops listening, without a task |

---

## UDP

### udp

```kyro
udp(port = 0, host = "0.0.0.0")
```

Opens a socket for single messages. They can get lost or arrive in another order. The result is a `UdpSocket`:

| Member | Description |
| :--- | :--- |
| `host`, `port` | The address of the socket |
| `send(data, host, port)` | Sends a message |
| `receive()` | Waits for a message and gives a dictionary with `data`, `host` and `port` of the sender |
| `receive_bytes()` | Like `receive()`, but `data` is a list of bytes |
| `close()` | Closes the socket, without a task |

```kyro
var net = use("std:net");

var server = await net.udp(host = "127.0.0.1");
var client = await net.udp(host = "127.0.0.1");
await client.send("ping", "127.0.0.1", server.port);
echo (await server.receive())["data"]; // ping
```

---

## WebSocket

### websocket

```kyro
websocket(url, headers = nil)
```

Connects to a WebSocket server. [`lib:websocket`](../lib/websocket.md) is easier to use, and can also run a server. The URL starts with `ws://`, or `wss://` for an encrypted connection. The result is a `WebSocket`:

| Member | Description |
| :--- | :--- |
| `send(data)` | Sends a text message, or a binary one for a list of bytes |
| `receive()` | Waits for a message and gives a string, a list of bytes, or `nil` if the connection was closed |
| `close(code = 1000, reason = "")` | Closes the connection |
| `close_info()` | The code and reason sent by the other side when it closed the connection, or `nil` |
| `protocol` | The protocol that the server chose, or `nil` |

```kyro
var net = use("std:net");

var socket = await net.websocket("wss://ws.postman-echo.com/raw");
await socket.send("hello");
echo await socket.receive(); // hello
await socket.close();
```

---

## DNS and URLs

### resolve

```kyro
resolve(host)
```

Looks up a host name. The result is a list of IP addresses.

### parse_url

```kyro
parse_url(url, base = nil, params = nil)
```

Splits a URL into a dictionary with `href`, `scheme`, `username`, `password`, `host`, `port`, `path`, `query`, `params` and `fragment`. A relative URL needs a `base`, and `params` are added to the query. Throws `ValueError` if the URL isn't valid. The [`Url`](../lib/http.md#url) class of `lib:http` is easier to use.

### encode

```kyro
encode(text)
```

Escapes text so it can be part of a URL: `encode("a b/c")` is `"a%20b%2Fc"`.

### decode

```kyro
decode(text)
```

Turns the escapes in a part of a URL back into text: `decode("a%20b")` is `"a b"`. This is the opposite of `encode()`.

### encode_query

```kyro
encode_query(params)
```

Creates a query string from a dictionary or a list of `[name, value]` pairs. A list as value repeats the name, and `nil` leaves it out.

```kyro
var net = use("std:net");

echo net.encode_query({"q": "big cats", "tag": [1, 2]}); // q=big+cats&tag=1&tag=2
```

### decode_query

```kyro
decode_query(text)
```

Splits a query string into a list of `[name, value]` pairs. This is the opposite of `encode_query()`. A `?` at the start is ignored.

```kyro
var net = use("std:net");

echo net.decode_query("q=big+cats&tag=1"); // [["q", "big cats"], ["tag", "1"]]
```

---

## HTTP

[`lib:http`](../lib/http.md) is built on these two functions and is easier to use.

### http_client

```kyro
http_client(redirects = 10, cookies = true, verify = true, proxy = nil)
```

Creates a client for HTTP requests, which reuses connections.

* **Parameters:**
    * `redirects` *(Number, optional)*: How many redirects to follow, up to 100. `0` follows none.
    * `cookies` *(Bool, optional)*: Whether to remember cookies.
    * `verify` *(Bool, optional)*: `false` accepts invalid certificates, which is unsafe outside of tests.
    * `proxy` *(String, optional)*: The URL of a proxy. By default, the settings of the system are used.

The result is a `HttpClient`:

| Member | Description |
| :--- | :--- |
| `send(method, url, headers = nil, body = nil, form = nil, files = nil, username = nil, password = nil, timeout = 30000, path = nil)` | Sends a request and gives a dictionary with `status`, `reason`, `url`, `headers` and `body`. With `path`, the content of a successful response is saved in that file, and the dictionary also has its `path` and `size` |

`headers` is a dictionary or a list of `[name, value]` pairs, and a list in the response. `files` contains field names and paths. `timeout` is in milliseconds, and `nil` means no limit. The `body` of the response has a `size` and the methods `text()` and `bytes()`.

```kyro
var net = use("std:net");

var client = net.http_client();
var response = await client.send("GET", "https://example.com");
echo response["status"];             // 200
echo response["body"].size > 0;      // true
```

### http_listen

```kyro
http_listen(port = 0, host = "127.0.0.1", max_body = 10485760)
```

Waits for HTTP requests from other programs.

* **Parameters:**
    * `port` *(Number, optional)*: The port. `0` picks a free one.
    * `host` *(String, optional)*: The address to listen on. The default is only reachable from this computer.
    * `max_body` *(Number, optional)*: The largest content of a request in bytes. Larger requests get status 413.

The result is a `HttpListener`:

| Member | Description |
| :--- | :--- |
| `host`, `port` | The address it listens on |
| `accept()` | Waits for the next request and gives it as a dictionary |
| `close()` | Stops listening, and waits up to 5 seconds for running requests |

A request has these keys:

* `method`, `target`, `headers`, `body`: What the client sent. The target is the path with the query, such as `"/search?q=cats"`.
* `host`, `port`: The address of the client.
* `respond`: A function `respond(status = 200, headers = nil, body = "", path = nil)` that answers the request. With `path`, the content of that file is sent.
* `is_websocket`: Whether the client asks for a WebSocket.
* `accept_websocket`: A function `accept_websocket(protocol = nil)` that accepts it and gives a task with a `WebSocket`.

```kyro
var net = use("std:net");

var listener = await net.http_listen(8000);
while (true) {
    var request = await listener.accept();
    request["respond"](200, {"content-type": "text/plain"}, "hello");
}
```
