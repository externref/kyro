---
title: lib modules
---

## library modules

The `lib` module group consists of library files written in Kyro itself, which `kyro init` copies into the `.kyro/lib` folder of a [project](../projects.md). Only scripts in a project can use them.

These can be imported into your scripts using the `use` function with a `lib:<module name>` prefix and stored in a namespace.

**Example**
```kyro
var math = use("lib:math");
```

!!! info "Quick Note:"
    You can view a module's public functions and variables at runtime using the `dir` function:

        :::kyro
        var json = use("lib:json");
    
        echo dir(json); 
      

## index of `lib` modules

* [lib:datetime](./datetime.md): high-level object-oriented date and time utilities.
* [lib:http](./http.md): HTTP client and web apps.
* [lib:json](./json.md): encoder and decoder for JSON strings and files.
* [lib:log](./log.md): log messages with levels, in the console and in files.
* [lib:math](./math.md): mathematical constants and trigonometric functions.
* [lib:path](./path.md): object-oriented path manipulation and filesystem utilities.
* [lib:websocket](./websocket.md): WebSocket client and server.
