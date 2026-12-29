---
title: json
---

This module converts between JSON and Kyro values. [`lib:json`](../lib/json.md) adds functions for files.

**Include using**

```kyro
var json = use("std:json");
```

### parse

```kyro
parse(text)
```

Converts JSON text to a Kyro value. Throws `ValueError` if the text isn't valid JSON.

### stringify

```kyro
stringify(value, indent = nil)
```

Converts a value to JSON text, like [`dumps()`](../lib/json.md#dumps).
