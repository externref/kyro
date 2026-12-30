---
title: inspect
---

This module looks into functions, classes and values while a script runs.

**Include using**

```kyro
var inspect = use("std:inspect");
```

The examples use these definitions:

```kyro
class Animal {
    var legs = 4;
    fn __init__(self, name, age = 1) { self.name = name; self.age = age; }
    fn speak(self) { return "I am ${self.name}"; }
    property is_old(self) { return self.age > 10; }
}

class Cat < Animal {}

var tom = Cat("Tom");
```

---

## Functions

### parameters

```kyro
parameters(function)
```

Lists the parameters of a function as dictionaries with `name`, `required` and `default`. For a class, these are the parameters of `__init__`. `self` is left out. Default values are calculated each time.

```kyro
echo inspect.parameters(Cat)[1]["name"]; // age
```

### signature

```kyro
signature(function)
```

Describes how to call a function or class.

```kyro
echo inspect.signature(Cat); // Cat(name, age = 1)
```

### call

```kyro
call(function, arguments = [])
```

Calls a function or class with a list of arguments, or a dictionary of arguments by name.

```kyro
var cat = inspect.call(Cat, {"name": "Mia", "age": 12});
echo cat.is_old; // true
```

### is_async

```kyro
is_async(function)
```

Returns `true` for an `async fn`.

---

## Classes and values

### type_name

```kyro
type_name(value)
```

Gives the name of a value's type, such as `"Number"`, or the class of an instance.

```kyro
echo inspect.type_name(tom); // Cat
```

### fields

```kyro
fields(value)
```

Gives a dictionary with the fields of an instance or module, or the variables of a class, including those it inherits.

```kyro
echo inspect.fields(tom);          // name and age
echo inspect.fields(Cat)["legs"];  // 4
```

### methods

```kyro
methods(value)
```

Gives a dictionary with the methods of a class or instance, including those it inherits. Those of an instance can be called without passing `self`.

```kyro
echo inspect.methods(tom)["speak"](); // I am Tom
```

### properties

```kyro
properties(value)
```

Lists the names of the properties of a class or instance.

### has

```kyro
has(value, name)
```

Checks if a value has a member. Properties are not run.

### get

```kyro
get(value, name, default = nil)
```

Reads a member by its name, or gives `default` if there is none.

```kyro
echo inspect.get(tom, "name");        // Tom
echo inspect.get(tom, "color", "?");  // ?
```

### set

```kyro
set(instance, name, value)
```

Changes a field of an instance by its name.

### copy

```kyro
copy(instance)
```

Creates another instance of the same class with the same fields, without calling `__init__`. Lists, dictionaries and instances in the fields are shared, not copied.

```kyro
var twin = inspect.copy(tom);
twin.name = "Tim";
echo tom.name; // Tom
```

### superclasses

```kyro
superclasses(class)
```

Lists the classes that a class directly inherits from.

### is_subclass

```kyro
is_subclass(class, parent)
```

Checks if a class is another class or inherits from it.
