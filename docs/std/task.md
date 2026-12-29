---
title: task
---

This module contains functions to run and wait for tasks. See [Async Functions & Tasks](../syntax.md#async-functions-tasks) for how `async` and `await` work.

**Include using**

```kyro
var task = use("std:task");
```

All of these functions return a `Task` right away, so `await` it to get the result.

!!! warning "Blocking functions"
    Only one task runs at a time, and others get their turn when it reaches an `await`. Functions of other modules that wait, such as `sleep()` in `std:time`, `execute()` in `std:os` and `input()` in `std:io`, stop all tasks until they are done.

---

### sleep

```kyro
sleep(ms)
```

Waits for some time while other tasks run. Throws `ValueError` if `ms` is negative.

* **Parameters:**
    * `ms` *(Number)*: The time to wait in milliseconds.
* **Returns:** *(Task)* A task without a result.

```kyro
var task = use("std:task");

await task.sleep(100);
```

### all

```kyro
all(tasks)
```

Waits for all tasks. If one fails, its error is thrown right away and the others are cancelled.

* **Parameters:**
    * `tasks` *(List)*: The tasks to wait for.
* **Returns:** *(Task)* A task whose result is a list of the results, in the order of `tasks`.

```kyro
var task = use("std:task");

async fn square(x) {
    await task.sleep(100);
    return x * x;
}

echo await task.all([1, 2, 3].map(square)); // [1, 4, 9], after 100 ms
```

### race

```kyro
race(tasks)
```

Waits for the first task that is done, and cancels the others. Throws `ValueError` if the list is empty.

* **Parameters:**
    * `tasks` *(List)*: The tasks to wait for.
* **Returns:** *(Task)* A task with the result or the error of the first task.

```kyro
var task = use("std:task");

async fn answer(name, ms) {
    await task.sleep(ms);
    return name;
}

echo await task.race([answer("slow", 500), answer("fast", 10)]); // "fast"
```

### timeout

```kyro
timeout(task, ms)
```

Limits the time to wait for a task. After that, the task is cancelled and `TimeoutError` is thrown.

* **Parameters:**
    * `task` *(Task)*: The task to wait for.
    * `ms` *(Number)*: The time limit in milliseconds.
* **Returns:** *(Task)* A task with the result of the given one.

```kyro
var task = use("std:task");

try {
    await task.timeout(task.sleep(5000), 100);
} catch (e) {
    echo e; // TimeoutError: Timed out after 100 ms.
}
```

### read_file

```kyro
read_file(path)
```

Reads a file as text, like [`std:fs`](./fs.md#read_file). Throws `IOError` if it can't be read.

* **Parameters:**
    * `path` *(String)*: The path of the file.
* **Returns:** *(Task)* A task whose result is the content.

### write_file

```kyro
write_file(path, content)
```

Writes text to a file, replacing its content. Throws `IOError` if it can't be written.

* **Parameters:**
    * `path` *(String)*: The path of the file.
    * `content` *(Any)*: The text to write. Other values are converted to text.
* **Returns:** *(Task)* A task without a result.

```kyro
var task = use("std:task");

await task.write_file("notes.txt", "hello");
echo await task.read_file("notes.txt"); // "hello"
```

### execute

```kyro
execute(command, args = [])
```

Runs a program, like [`std:os`](./os.md#execute). The program gets no input, and is stopped if the task is cancelled. Throws `IOError` if it can't be started.

* **Parameters:**
    * `command` *(String)*: The program to run.
    * `args` *(List, optional)*: The arguments, which must be strings. Defaults to `[]`.
* **Returns:** *(Task)* A task whose result is a dictionary with `exit_code`, `stdout`, and `stderr`.

```kyro
var task = use("std:task");

var results = await task.all([
    task.execute("git", ["--version"]),
    task.execute("cargo", ["--version"])
]);
echo results.map(fn(result) { return result["stdout"].trim(); });
```
