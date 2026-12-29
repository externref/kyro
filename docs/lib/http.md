---
title: http
---

This module sends HTTP requests and creates web apps.

**Include using**

```kyro
var http = use("lib:http");
```

Requests run as [tasks](../syntax.md#async-functions-tasks), so `await` them. Several can run at the same time:

```kyro
var http = use("lib:http");
var task = use("std:task");

var response = await http.get("https://example.com");
echo response.status; // 200
echo response.text();

var pages = await task.all([
    http.get("https://example.com"),
    http.get("https://example.org")
]);
```

---

## Requests

These functions send single requests. Pass the optional parameters by name.

### request

```kyro
request(
    method, url, params = nil, headers = {}, body = nil, json = nil, form = nil, files = nil,
    auth = nil, token = nil, timeout = nil, path = nil
)
```

Sends a request with any method.

* **Parameters:**
    * `method` *(String)*: The method, such as `"GET"`.
    * `url` *(String | Url)*: Where to send the request.
    * `params` *(Dict, optional)*: Values to add to the query of the URL.
    * `headers` *(Dict, optional)*: Headers to send.
    * `body` *(String | List, optional)*: Text or a list of bytes to send.
    * `json` *(Any, optional)*: A value to send as JSON.
    * `form` *(Dict, optional)*: Form fields to send.
    * `files` *(Dict, optional)*: Files to upload, as field names and paths. Can be combined with `form`.
    * `auth` *(List, optional)*: A user name and password, such as `["ada", "secret"]`.
    * `token` *(String, optional)*: A token for the `Authorization: Bearer` header.
    * `timeout` *(Number, optional)*: The time limit in milliseconds, 30 seconds by default. `0` means no limit. With `path`, it limits the wait for each part.
    * `path` *(String, optional)*: A file to save the content of a successful response in.
* **Returns:** *(Task)* Gives a [`Response`](#response). A status such as 404 is not an error; use `ok` or `raise_for_status()` to check it. If no response arrives, `NetworkError` or `TimeoutError` is thrown.

```kyro
var http = use("lib:http");

var response = await http.request("GET", "https://httpbin.org/get", params = {"q": "cats"});
echo response.json()["args"]; // {"q": "cats"}
```

### get / head

```kyro
get(url, params = nil, headers = {}, auth = nil, token = nil, timeout = nil)
head(url, params = nil, headers = {}, auth = nil, token = nil, timeout = nil)
```

* **`get`**: Sends a `GET` request, which reads something. The parameters work as in `request()`.
* **`head`**: Sends a `HEAD` request, which is like `GET` but only gives the status and headers. The parameters work as in `request()`.

### post / put / patch / delete

```kyro
post(url, body = nil, json = nil, form = nil, files = nil, params = nil, headers = {}, auth = nil, token = nil, timeout = nil)
put(url, body = nil, json = nil, form = nil, files = nil, params = nil, headers = {}, auth = nil, token = nil, timeout = nil)
patch(url, body = nil, json = nil, form = nil, files = nil, params = nil, headers = {}, auth = nil, token = nil, timeout = nil)
delete(url, body = nil, json = nil, params = nil, headers = {}, auth = nil, token = nil, timeout = nil)
```

* **`post`**: Sends a `POST` request, often to create something. The parameters work as in `request()`.
* **`put`**: Sends a `PUT` request, often to replace something. The parameters work as in `request()`.
* **`patch`**: Sends a `PATCH` request, often to change a part of something. The parameters work as in `request()`.
* **`delete`**: Sends a `DELETE` request. The parameters work as in `request()`.

```kyro
var http = use("lib:http");

var response = await http.post("https://httpbin.org/post", json = {"name": "Ada"}, timeout = 5000);
echo response.raise_for_status().json()["json"];
```

### download

```kyro
download(url, path, params = nil, headers = {}, auth = nil, token = nil, timeout = nil)
```

Saves a file without keeping it in memory. The file only appears when it is complete. Throws [`HttpError`](#httperror) if the status isn't successful.

* **Parameters:**
    * `url` *(String | Url)*: The URL of the file.
    * `path` *(String)*: Where to save the file.
    * `params` *(Dict, optional)*: Values to add to the query of the URL.
    * `headers` *(Dict, optional)*: Headers to send.
    * `auth` *(List, optional)*: A user name and password.
    * `token` *(String, optional)*: A token for the `Authorization: Bearer` header.
    * `timeout` *(Number, optional)*: The time limit in milliseconds for each part, not for the whole download.
* **Returns:** *(Task)* Gives a [`Response`](#response) with the `path` and `size` of the file.

```kyro
var http = use("lib:http");

var saved = await http.download("https://example.com/", "page.html");
echo "${saved.size} bytes";
```

### Response

```kyro
Response(data)
```

The answer to a request. Requests create it, so scripts don't have to.

| Member | Description |
| :--- | :--- |
| `status`, `reason` | Such as `404` and `"Not Found"`. |
| `ok` | `true` for a status from 200 to 299. |
| `url` | The final URL, after redirects. |
| `headers` | The [`Headers`](#headers). |
| `text()` | Returns the content as text. |
| `json()` | Converts the content from JSON. Throws `ValueError` if it isn't valid. |
| `bytes()` | Returns the content as a list of bytes. |
| `size` | The number of bytes. |
| `path` | The file it was saved in, or `nil`. |
| `raise_for_status()` | Throws [`HttpError`](#httperror) for a status from 400, and otherwise returns the response. |

### HttpError

```kyro
HttpError(message, response = nil)
```

Thrown by `raise_for_status()` and `download()` when the status of a response isn't successful.

* **Parameters:**
    * `message` *(String)*: What went wrong.
    * `response` *(Response, optional)*: The response, which is kept in the `response` field.

### Client

```kyro
Client(
    base_url = "", headers = {}, token = nil, timeout = 30000, redirects = 10, cookies = true,
    verify = true, proxy = nil
)
```

Shares settings between requests, and remembers cookies.

* **Parameters:**
    * `base_url` *(String | Url, optional)*: Added in front of URLs that aren't complete.
    * `headers` *(Dict, optional)*: Headers to send with every request, including those to a full URL on another host.
    * `token` *(String, optional)*: A token for the `Authorization: Bearer` header of every request, also on other hosts.
    * `timeout` *(Number, optional)*: The time limit in milliseconds. `0` means no limit.
    * `redirects` *(Number, optional)*: How many redirects to follow, up to 100. `0` follows none.
    * `cookies` *(Bool, optional)*: Whether to remember cookies.
    * `verify` *(Bool, optional)*: `false` accepts invalid certificates, which is unsafe outside of tests.
    * `proxy` *(String, optional)*: The URL of a proxy. By default, the settings of the system are used.

It has all functions above, such as `client.get()` and `client.download()`.

```kyro
var http = use("lib:http");

var api = http.Client("https://api.github.com", headers = {"Accept": "application/json"});
var repo = (await api.get("/repos/rust-lang/rust")).json();
echo repo["full_name"];
```

---

## Apps

### App

```kyro
App(
    title = "Kyro", version = "0.1.0", description = nil, docs = "/docs", max_body = 10485760,
    dependencies = []
)
```

A web app. Functions are connected to paths with pipelines, and their parameters say what they need from the request.

* **Parameters:**
    * `title` *(String, optional)*: The name of the app in its documentation.
    * `version` *(String, optional)*: The version of the app in its documentation.
    * `description` *(String, optional)*: A text for the documentation.
    * `docs` *(String, optional)*: The path of the documentation. `nil` turns it off.
    * `max_body` *(Number, optional)*: The largest content of a request in bytes, 10 MB by default.
    * `dependencies` *(List, optional)*: Functions to run before every route, each as `Depends(function)`.

```kyro
var http = use("lib:http");

var app = http.App(title = "Shop");

class Item < http.Model {
    var name = String;
    var price = http.Field(Number, min = 0);
    var tags = [];
}

fn home() {
    return http.html("<h1>Hello!</h1>");
} |> app.get("/");

fn read_item(id = Number, details = false) {
    return {"id": id, "details": details};
} |> app.get("/items/{id}");

async fn create_item(item = Item) {
    return item;
} |> app.post("/items", status = 201);

await app.start(8000);
echo "http://127.0.0.1:${app.port}/docs";
```

`/items/7?details=true` calls `read_item(7, true)`. A request that doesn't fit, such as `/items/x`, gets status 422 and a list of the problems, and the function isn't called.

| Member | Description |
| :--- | :--- |
| `host`, `port` | The address of the running app. |
| `middleware(function)` | Adds a function with the parameters `request` and `next`, which runs around every request. Returns the function. |
| `on_error(type)` | Answers errors of a class and its subclasses. It returns a function that takes the handler, which gets the request and the error. |
| `on_start(function)` | Adds a function that runs before the app starts. Returns the function. |
| `on_stop(function)` | Adds a function that runs after the app stops. Returns the function. |
| `stop()` | Finishes running requests, closes all WebSockets and stops the app. Returns a task. |
| `openapi()` | Returns the description of the app in the OpenAPI format, as a dictionary. |

An app is also a [`Router`](#router), so it has `get()`, `post()`, `route()`, `websocket()`, `include()`, `files()` and the other functions to add routes.

* The first route that matches is used, so add `/users/me` before `/users/{id}`.
* A handler can be an async function. Only one runs at a time between two `await`s, so avoid [blocking functions](../std/task.md).

A handler returns a [`Reply`](#reply), or a value that is turned into one: a dictionary, list or model is sent as JSON, `nil` as an empty reply, and anything else as text. Use `http.json(value)` to send other values as JSON.

#### start

```kyro
start(port = 0, host = "127.0.0.1")
```

Starts the app. The script then keeps running until the app is stopped.

* **Parameters:**
    * `port` *(Number, optional)*: The port. `0` picks a free one, which is then in the `port` field.
    * `host` *(String, optional)*: The address to listen on. The default is only reachable from this computer; use `"0.0.0.0"` to accept requests from the network.
* **Returns:** *(Task)* Gives the app itself once it is ready.

#### cors

```kyro
cors(origins = ["*"], methods = nil, headers = nil, credentials = false, max_age = 600)
```

Lets websites on other origins use the app.

* **Parameters:**
    * `origins` *(List, optional)*: The origins to allow, such as `"https://example.com"`. By default, all.
    * `methods` *(List, optional)*: The methods to allow. By default, all.
    * `headers` *(List, optional)*: The request headers to allow. By default, all.
    * `credentials` *(Bool, optional)*: Allows cookies. This needs a list of origins instead of `"*"`.
    * `max_age` *(Number, optional)*: How many seconds browsers remember the answer.
* **Returns:** *(App)* The app itself.

```kyro
app.cors(["https://example.com"], credentials = true);
```

### Parameters

The default value of a parameter gives its type. Values from the URL are converted to it:

| Parameter | Meaning |
| :--- | :--- |
| `id`, with `{id}` in the path | Text from the path. |
| `id = Number`, with `{id}` in the path | A number from the path. |
| `q` or `q = String` | Required text from the query, such as `?q=cats`. |
| `limit = 10`, `deep = false` | An optional number, `true` or `false` from the query. |
| `q = nil` | Optional text from the query. |
| `tag = [String]` | A list from the query: `?tag=a&tag=b`. |
| `item = Item` | A [`Model`](#model) from the JSON content. |
| `data = Dict` | Any JSON object. |
| `request` | The [`Request`](#request). |

Several parameters with JSON content are read from an object with their names. JSON is only accepted with the header `Content-Type: application/json`.

Use the functions below to read a parameter from another place.

### Query / Path / Header / Cookie / Form / Body

```kyro
Query(spec = String, name = nil)
Path(spec = String, name = nil)
Header(spec = String, name = nil)
Cookie(spec = String, name = nil)
Form(spec = String, name = nil)
Body(spec = nil, name = nil)
```

* **`Query`**: Reads a parameter from the query of the URL.
* **`Path`**: Reads a parameter from the path.
* **`Header`**: Reads a parameter from a header. The parameter `user_agent` reads the header `User-Agent`.
* **`Cookie`**: Reads a parameter from a cookie.
* **`Form`**: Reads a parameter from a submitted form. A model reads all of its fields. File uploads are not supported.
* **`Body`**: Reads a parameter from the JSON content.

* **Parameters:**
    * `spec` *(Any, optional)*: A type, a default value or a `Field`.
    * `name` *(String, optional)*: The name in the request, if it differs from the parameter.

```kyro
fn login(user = http.Form(String), user_agent = http.Header(nil), session = http.Cookie(nil)) {
    return http.redirect("/").set_cookie("session", "...");
} |> app.post("/login");
```

### Model

```kyro
Model(values = {}, from_text = false)
```

The base of classes that describe data. Each `var` declares a field with a type or a default value. Creating a model throws [`ValidationError`](#validationerror) if the values don't fit. Values without a declared field are ignored.

* **Parameters:**
    * `values` *(Dict, optional)*: The values of the fields.
    * `from_text` *(Bool, optional)*: `true` converts texts such as `"12"` to the types of the fields.

```kyro
class Address < http.Model {
    var city = String;
}

class User < http.Model {
    "Someone with an account.";

    var name = http.Field(String, min = 1, max = 50);
    var age = nil;
    var address = Address;
    var roles = ["reader"];
    var friends = [String];

    fn validate(self) {
        if (self.roles.contains("admin") and self.age == nil) {
            throw ValueError("admins need an age");
        }
    }
}

var user = User({"name": "Ada", "address": {"city": "London"}, "friends": []});
echo user.address.city; // London
echo user.to_dict();
```

`[String]` is a required list of texts, while a list of values such as `["reader"]` is a default.

| Member | Description |
| :--- | :--- |
| `validate()` | Does nothing by default. Override it to check the values together; a `ValueError` it throws is added to the problems. |
| `to_dict()` | Returns the values as a dictionary, with the models inside converted too. |

### ValidationError

```kyro
ValidationError(errors)
```

Thrown when values don't fit a model. The message describes all problems.

* **Parameters:**
    * `errors` *(List)*: The problems, which are kept in the `errors` field. Each is a dictionary with `loc`, the place as a list of names, and `msg`.

### Field

```kyro
Field(
    type = nil, default = REQUIRED, min = nil, max = nil, whole = false, choices = nil,
    description = nil
)
```

Describes a value with limits, for a model or a parameter.

* **Parameters:**
    * `type` *(Class | List, optional)*: `String`, `Number`, `Bool`, `List`, `Dict`, a model, a list such as `[Item]`, or `nil` for anything.
    * `default` *(Any, optional)*: The value to use if there is none. Without it, a value is required.
    * `min` *(Number, optional)*: The smallest number, or the shortest length of texts and lists.
    * `max` *(Number, optional)*: The largest number, or the longest length of texts and lists.
    * `whole` *(Bool, optional)*: `true` only accepts whole numbers.
    * `choices` *(List, optional)*: The only values to accept.
    * `description` *(String, optional)*: A text for the documentation of the app.

```kyro
fn search(q = http.Field(String, min = 3), page = http.Field(Number, 1, min = 1, whole = true)) {
    return {"q": q, "page": page};
} |> app.get("/search");
```

| Member | Description |
| :--- | :--- |
| `is_required` | `true` if there is no default value. |
| `is_structured` | `true` for dictionaries, models and lists of them, which are read from JSON content. |
| `get_default()` | Returns the default value. Lists and dictionaries are copied. |

### Depends

```kyro
Depends(function)
```

Fills a parameter with the result of another function, which can have the same kinds of parameters and its own dependencies. It runs once for each request, however often it is used.

* **Parameters:**
    * `function` *(Callable)*: The function to run, which can be async.

```kyro
async fn current_user(token = http.Header(nil, "x-token")) {
    if (token != "secret") {
        throw http.HttpException(401, "Please log in.");
    }
    return "ada";
}

fn profile(user = http.Depends(current_user)) {
    return {"name": user};
} |> app.get("/me");
```

To run it without using its result, pass `dependencies = [http.Depends(current_user)]` to a route, router or app. The dependencies of an app must be given before its routes are added.

### Router

```kyro
Router(prefix = "", tags = [], dependencies = [])
```

Groups routes, for example in another file. `include()` adds them to an app or another router.

* **Parameters:**
    * `prefix` *(String, optional)*: Added in front of all paths.
    * `tags` *(List, optional)*: Groups for the documentation of the app.
    * `dependencies` *(List, optional)*: Functions to run before every route, each as `Depends(function)`.

```kyro
var admin = http.Router("/admin", tags = ["admin"], dependencies = [http.Depends(current_user)]);

fn stats() {
    return {"visits": 3};
} |> admin.get("/stats");

app.include(admin);
```

| Member | Description |
| :--- | :--- |
| `get(path, status = nil, tags = [], summary = nil, dependencies = [], hidden = false)` | Connects a function to `GET` requests. The parameters work as in `route()`. |
| `post(path, status = nil, tags = [], summary = nil, dependencies = [], hidden = false)` | Connects a function to `POST` requests. The parameters work as in `route()`. |
| `put(path, status = nil, tags = [], summary = nil, dependencies = [], hidden = false)` | Connects a function to `PUT` requests. The parameters work as in `route()`. |
| `patch(path, status = nil, tags = [], summary = nil, dependencies = [], hidden = false)` | Connects a function to `PATCH` requests. The parameters work as in `route()`. |
| `delete(path, status = nil, tags = [], summary = nil, dependencies = [], hidden = false)` | Connects a function to `DELETE` requests. The parameters work as in `route()`. |
| `websocket(path, dependencies = [], protocols = [])` | Connects a function to WebSockets. `protocols` lists the protocols it accepts, and the other parameters work as in `route()`. |
| `include(router, prefix = "")` | Adds the routes that another router has at this time, with `prefix` in front of their paths. Returns the router itself. |
| `files(path, folder)` | Sends the files in a folder, for paths that start with `path`. For a folder, its `index.html` is sent. Returns the router itself. |

#### route

```kyro
route(
    method, path, status = nil, tags = [], summary = nil, dependencies = [], hidden = false,
    protocols = []
)
```

Connects a function to a path, for any method. It returns a function that takes the handler, so use it with a pipeline.

* **Parameters:**
    * `method` *(String)*: The method, such as `"GET"`.
    * `path` *(String)*: The path. `{name}` matches one part, and `{name:path}` at the end matches the rest.
    * `status` *(Number, optional)*: The status of a successful answer. By default 200, or 204 without content.
    * `tags` *(List, optional)*: Groups for the documentation of the app.
    * `summary` *(String, optional)*: A title for the documentation. By default, it is made from the name of the function.
    * `dependencies` *(List, optional)*: Functions to run first, each as `Depends(function)`.
    * `hidden` *(Bool, optional)*: `true` leaves the route out of the documentation.
    * `protocols` *(List, optional)*: The protocols a WebSocket accepts.
* **Returns:** *(Callable)* A function that adds a handler and returns it.

```kyro
fn check() {
    return "ready";
} |> app.route("GET", "/status", tags = ["health"]);
```

### Middleware

`app.middleware` adds a function that runs around every request. `next(request)` gives the reply. The first middleware that was added is the outermost. WebSockets don't pass through it.

```kyro
async fn add_version(request, next) {
    var reply = await next(request);
    reply.headers["x-version"] = "1";
    return reply;
} |> app.middleware;
```

### Errors

Throw [`HttpException`](#httpexception) to stop a handler and answer with a status. Other errors are printed, and the client gets status 500. `on_error` changes the answer for a class of errors and its subclasses; the first function that fits is used:

```kyro
fn not_there(request, error) {
    return http.Reply({"problem": error.message}, 404);
} |> app.on_error(IndexError);
```

### HttpException

```kyro
HttpException(status, detail = nil, headers = {})
```

Stops a handler and answers with an error, as `{"detail": ...}`.

* **Parameters:**
    * `status` *(Number)*: The status, such as `404`.
    * `detail` *(Any, optional)*: What went wrong. By default, the name of the status, such as `"Not Found"`.
    * `headers` *(Dict, optional)*: Headers to send.

```kyro
throw http.HttpException(404, "There is no such item.");
```

### RequestError

```kyro
RequestError(errors)
```

Thrown when a request doesn't fit the parameters of a handler. It inherits from [`ValidationError`](#validationerror). The client gets status 422 and the problems, unless `on_error()` changes the answer.

* **Parameters:**
    * `errors` *(List)*: The problems, as in `ValidationError`.

### WebSockets

A function with a `socket` parameter talks to a [`WebSocket`](./websocket.md#websocket). Other parameters work as above, except those that need content. The connection closes when the function ends. If a dependency throws an error, the connection is refused.

```kyro
async fn echo_back(socket, name = "you") {
    var message = await socket.receive();
    while (message != nil) {
        await socket.send("${name}: ${message}");
        message = await socket.receive();
    }
} |> app.websocket("/echo");
```

Browsers let any website open WebSockets and send your cookies along. If you use cookies to log in, compare `socket.headers["origin"]` with your own address. See [`lib:websocket`](./websocket.md) for rooms and the client.

### Documentation of the app

`/openapi.json` describes the app in the OpenAPI format, and `/docs` shows it as a page to try requests. Doc strings of functions and models are included. The page loads Swagger UI from `cdn.jsdelivr.net`, so it needs the internet. `docs = nil` turns both off.

### Request

```kyro
Request(data)
```

A request that an app received. Handlers get it with a parameter named `request`.

| Member | Description |
| :--- | :--- |
| `method`, `path` | Such as `"GET"` and `"/users/7"`. |
| `params` | The matched parts of the path. |
| `query` | The values in the query of the URL. |
| `headers` | The [`Headers`](#headers). |
| `cookies` | A dictionary of cookies. |
| `text()` | Returns the content as text. |
| `json()` | Converts the content from JSON. Throws `ValueError` if it isn't valid. |
| `bytes()` | Returns the content as a list of bytes. |
| `form()` | Returns the fields of a submitted form as a dictionary. |
| `host`, `port` | The address of the client. |
| `state` | A dictionary to share values between middleware and handlers. |

### Reply

```kyro
Reply(body = nil, status = nil, headers = {}, path = nil)
```

Sets the content, status and headers of an answer.

* **Parameters:**
    * `body` *(Any, optional)*: The content. A dictionary, list or model is sent as JSON, and anything else as text.
    * `status` *(Number, optional)*: The status. By default 200, or 204 without content.
    * `headers` *(Dict, optional)*: Headers to send. A list as value sends the header several times.
    * `path` *(String, optional)*: A file to send instead of `body`.

| Member | Description |
| :--- | :--- |
| `body`, `path` | The text, or the file to send instead. |
| `status` | The status. |
| `headers` | A dictionary of headers, with names in lower case. |

#### set_cookie

```kyro
set_cookie(
    name, value, max_age = nil, path = "/", http_only = true, secure = false,
    same_site = "Lax"
)
```

Adds a cookie.

* **Parameters:**
    * `name` *(String)*: The name.
    * `value` *(Any)*: The value, which is sent as text.
    * `max_age` *(Number, optional)*: The seconds until it expires. `0` deletes it. By default, it lasts until the browser is closed.
    * `path` *(String, optional)*: Only pages below this path get the cookie.
    * `http_only` *(Bool, optional)*: Hides the cookie from scripts in the page.
    * `secure` *(Bool, optional)*: Only sends the cookie over `https`. Use `true` for websites with `https`.
    * `same_site` *(String, optional)*: `"Lax"`, `"Strict"` or `"None"`, for requests that come from other websites.
* **Returns:** *(Reply)* The reply itself.

```kyro
fn login() {
    return http.redirect("/").set_cookie("theme", "dark", max_age = 86400);
} |> app.post("/theme");
```

### html

```kyro
html(text, status = 200)
```

Creates a reply with an HTML page.

* **Parameters:**
    * `text` *(String)*: The page.
    * `status` *(Number, optional)*: The status.
* **Returns:** *(Reply)* The reply.

### json

```kyro
json(value, status = 200, headers = {})
```

Creates a reply with any value as JSON, including strings and `nil`.

* **Parameters:**
    * `value` *(Any)*: The value.
    * `status` *(Number, optional)*: The status.
    * `headers` *(Dict, optional)*: Headers to send.
* **Returns:** *(Reply)* The reply.

### file

```kyro
file(path, status = 200)
```

Creates a reply with the content of a file. Don't build the path from values of the request, as they could point outside of your folder; use `files()` of the app instead.

* **Parameters:**
    * `path` *(String)*: The file. Its extension gives the content type.
    * `status` *(Number, optional)*: The status.
* **Returns:** *(Reply)* The reply.

### redirect

```kyro
redirect(url, status = 302)
```

Creates a reply that sends the browser to another URL.

* **Parameters:**
    * `url` *(String | Url)*: The new URL, or a path such as `"/"`.
    * `status` *(Number, optional)*: The status, such as `301` for a permanent move.
* **Returns:** *(Reply)* The reply.

---

## Helpers

### Url

```kyro
Url(url, base = nil, params = nil)
```

Splits a URL into `href`, `scheme`, `username`, `password`, `host`, `port`, `path`, `query`, `params` and `fragment`. Every function of this module that needs a URL accepts it. Throws `ValueError` if the URL isn't valid.

* **Parameters:**
    * `url` *(String | Url)*: The URL. It can be relative if there is a `base`.
    * `base` *(String | Url, optional)*: The URL that a relative one starts from.
    * `params` *(Dict, optional)*: Values to add to the query.

| Member | Description |
| :--- | :--- |
| `join(url)` | Follows a relative link and returns a new `Url`. |
| `with_params(params)` | Adds values to the query and returns a new `Url`. |

```kyro
var http = use("lib:http");

var url = http.Url("https://example.com/docs/intro?lang=en");
echo url.host;                              // example.com
echo url.params["lang"];                    // en
echo url.join("../blog");                   // https://example.com/blog
echo url.with_params({"page": 2});          // https://example.com/docs/intro?lang=en&page=2
```

### Headers

```kyro
Headers(pairs = [])
```

The headers of a request or response. `headers["Content-Type"]` gives a value, or `nil` if there is none. Upper and lower case make no difference.

| Member | Description |
| :--- | :--- |
| `get(name, default = nil)` | Returns a value, or `default` if there is none. Repeated headers are joined with commas. |
| `get_all(name)` | Returns a list of all values, for headers such as `Set-Cookie` that can appear several times. |
| `has(name)` | Returns `true` if the header exists. |
