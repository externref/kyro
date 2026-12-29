---
title: websocket
---

This module sends and receives messages over WebSockets, as a client or a server.

**Include using**

```kyro
var websocket = use("lib:websocket");
```

Everything that waits returns a [task](../syntax.md#async-functions-tasks), so `await` it. Problems with the connection throw `NetworkError`.

---

### connect

```kyro
connect(url, headers = {}, protocols = [])
```

Connects to a server.

* **Parameters:**
    * `url` *(String)*: The URL. It starts with `ws://`, or `wss://` for an encrypted connection.
    * `headers` *(Dict, optional)*: Headers to send with the request.
    * `protocols` *(List, optional)*: The protocols to offer. The server picks one of them.
* **Returns:** *(Task)* Gives a [`WebSocket`](#websocket).

```kyro
var websocket = use("lib:websocket");

var socket = await websocket.connect("wss://ws.postman-echo.com/raw");
await socket.send("hello");
echo await socket.receive(); // hello
await socket.close();
```

### WebSocket

```kyro
WebSocket(native, path = nil, headers = nil)
```

A connection that sends and receives messages in both directions. `connect()` and servers create it, so scripts don't have to.

| Member | Description |
| :--- | :--- |
| `send(data)` | Sends text, or a binary message for a list of bytes. Returns a task. |
| `send_json(value)` | Sends a value as JSON. Returns a task. |
| `receive()` | Waits for a message. The task gives a string, a list of bytes, or `nil` if the connection was closed. |
| `receive_json()` | Waits for a message and converts it from JSON. The task gives `nil` if the connection was closed. |
| `each(handler)` | Calls a function with every message until the connection is closed. Returns a task. |
| `close(code = 1000, reason = "")` | Closes the connection. Your own codes start at 3000. Returns a task. |
| `is_open` | `false` once the connection is known to be closed. |
| `close_code` | The code the other side sent when it closed the connection, or `nil`. |
| `close_reason` | The reason the other side sent when it closed the connection, or `nil`. |
| `protocol` | The protocol both sides agreed on, or `nil`. |
| `path`, `headers` | The path and [`Headers`](./http.md#headers) of the request, on a server. For a client, `path` is the URL. |
| `state` | A dictionary for your own values. |

A connection that is lost without being closed only shows when sending or receiving fails.

### Server

```kyro
Server(max_message = 10485760)
```

Accepts WebSockets and passes them to your functions.

* **Parameters:**
    * `max_message` *(Number, optional)*: The largest message in bytes, 10 MB by default.

To combine WebSockets with web pages, use `app.websocket()` of [`lib:http`](./http.md#websockets) instead, which works the same way.

```kyro
var websocket = use("lib:websocket");

var server = websocket.Server();
var room = websocket.Room();

async fn chat(socket, name = "guest") {
    room.join(socket);
    await socket.each(fn(message) {
        return room.broadcast("${name}: ${message}");
    });
    room.leave(socket);
} |> server.route("/chat");

await server.start(9000);
```

The [parameters](./http.md#parameters) of the function can read the path, query, headers and cookies: `/chat?name=Ada` gives `name`.

| Member | Description |
| :--- | :--- |
| `host` | The address of the running server. |
| `port` | The port of the running server. |
| `stop()` | Closes all connections and stops the server. Returns a task. |

#### route

```kyro
route(path = "/", dependencies = [], protocols = [])
```

Connects a function to a path. It returns a function that takes the handler, so use it with a pipeline. A connection is closed when its function ends.

* **Parameters:**
    * `path` *(String, optional)*: The path. `{name}` matches one part.
    * `dependencies` *(List, optional)*: Functions to run first, each as `Depends(function)` of `lib:http`.
    * `protocols` *(List, optional)*: The protocols the server accepts.
* **Returns:** *(Callable)* A function that adds a handler and returns it.

#### start

```kyro
start(port = 0, host = "127.0.0.1")
```

Starts the server. The script then keeps running until the server is stopped.

* **Parameters:**
    * `port` *(Number, optional)*: The port. `0` picks a free one, which is then in the `port` property.
    * `host` *(String, optional)*: The address to listen on. The default is only reachable from this computer; use `"0.0.0.0"` to accept connections from the network.
* **Returns:** *(Task)* Gives the server itself once it is ready.

### Room

```kyro
Room()
```

A group of WebSockets that get the same messages.

| Member | Description |
| :--- | :--- |
| `join(socket)` | Adds a socket. |
| `leave(socket)` | Removes a socket. |
| `size` | The number of sockets. |
| `broadcast(data, except = nil)` | Sends a message to all sockets, apart from `except`. Sockets that are closed leave the room. Returns a task. |
| `broadcast_json(value, except = nil)` | Sends a value as JSON to all sockets, apart from `except`. Returns a task. |
