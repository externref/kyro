---
title: std modules
---

## Built-in Modules

The `std` module group consists of built-in modules for the language that are written and constructed natively in Rust.

These can be imported into your scripts using the `use` function with a `std:<module_name>` prefix and stored in a namespace. 

**Example**
```kyro
var io = use("std:io");
```

!!! info "Quick Note:"
    You can view a module's functions and properties at runtime using the `dir` function:

        :::kyro
        var io = use("std:io");
    
        echo dir(io); 
        

---

## Index of `std` Modules & Functions

* [std:canvas](./canvas.md): windows, drawing, keyboard and mouse input, and sounds.
* [std:crypto](./crypto.md): hashes, passwords, encryption, signatures and secure random values.
* [std:ffi](./ffi.md): implementation of foreign function interfaces to call C functions.
* [std:fs](./fs.md): file system operation related functions and variables.
* [std:inspect](./inspect.md): looks into functions, classes and values.
* [std:io](./io.md): module with functions for taking inputs and outputs to and from console.
* [std:json](./json.md): converts between JSON and Kyro values.
* [std:net](./net.md): TCP, UDP and WebSocket connections, DNS and URLs.
* [std:os](./os.md): functions and classes handling OS and environment related operations.
* [std:sqlite](./sqlite.md): SQLite databases.
* [std:task](./task.md): functions to run and wait for async tasks.
* [std:time](./time.md): module with system clock and time related functions.
* [std:util](./util.md): utility functions for conversions, shortcuts and language features.
