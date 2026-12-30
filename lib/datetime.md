---
title: datetime
---

This module contains high-level date and time manipulation utilities, extending the core `std:time` module with object-oriented representations.

**Include using**

```kyro
var datetime = use("lib:datetime");
```

### now

```kyro
now()
```

Returns a `DateTime` instance representing the current local date and time.

* **Returns:** *(DateTime)* A `DateTime` object initialized with the current system time.

```kyro
var datetime = use("lib:datetime");

var current = datetime.now();
echo current; // e.g. "2023-10-27 14:30:00"
```

### from_timestamp

```kyro
from_timestamp(ts)
```

Constructs a `DateTime` object from a numeric Unix timestamp. Throws a `ValueError` if the timestamp is negative.

* **Parameters:**
    * `ts` *(Number)*: The numeric Unix epoch timestamp (seconds since 1970-01-01).
* **Returns:** *(DateTime)* A new `DateTime` instance.

```kyro
var datetime = use("lib:datetime");

var dt = datetime.from_timestamp(1698417000.0);
echo dt.year; // 2023
```

### date_to_epoch

```kyro
date_to_epoch(year, month, day, hour, minute, second)
```

Converts the parts of a date and time to a Unix timestamp, without a time zone. Throws `ValueError` if a part is out of valid bounds.

* **Parameters:**
    * `year` *(Number)*: The calendar year.
    * `month` *(Number)*: Month (1-12).
    * `day` *(Number)*: Day of month (1-31).
    * `hour` *(Number)*: Hour (0-23).
    * `minute` *(Number)*: Minute (0-59).
    * `second` *(Number)*: Second (0-59).
* **Returns:** *(Number)* The seconds since 1970-01-01.

```kyro
var datetime = use("lib:datetime");

echo datetime.date_to_epoch(2024, 1, 1, 0, 0, 0); // 1704067200
```

### epoch_to_date

```kyro
epoch_to_date(timestamp)
```

Converts a Unix timestamp to the parts of a date and time, without a time zone. Throws `ValueError` if the timestamp is negative.

* **Parameters:**
    * `timestamp` *(Number)*: The seconds since 1970-01-01.
* **Returns:** *(Dict)* A dictionary with `year`, `month`, `day`, `hour`, `minute` and `second`.

```kyro
var datetime = use("lib:datetime");

echo datetime.epoch_to_date(1704067200)["year"]; // 2024
```

---

### TimeDelta (Class)

```kyro
TimeDelta(days = 0, hours = 0, minutes = 0, seconds = 0)
```

Represents a duration, which can be added to a `DateTime`.

* **Parameters:**
    * `days` *(Number, optional)*: The number of days.
    * `hours` *(Number, optional)*: The number of hours.
    * `minutes` *(Number, optional)*: The number of minutes.
    * `seconds` *(Number, optional)*: The number of seconds.

```kyro
var datetime = use("lib:datetime");

var delta = datetime.TimeDelta(days = 7, hours = 2);
echo delta.total_seconds(); // 612000
```

| Member | Description |
| :--- | :--- |
| `days`, `hours`, `minutes`, `seconds` | The values it was created with. |

#### total_seconds

```kyro
total_seconds()
```

Returns the total duration converted into seconds.

* **Returns:** *(Number)* Total duration in seconds.

---

### DateTime (Class)

```kyro
DateTime(year, month = 1, day = 1, hour = 0, minute = 0, second = 0)
```

The primary class representing a calendar date and time. Throws `ValueError` if component values (month, day, hour, minute, second) are out of valid bounds.

* **Parameters:**
    * `year` *(Number)*: The calendar year.
    * `month` *(Number, optional)*: Month (1-12). Defaults to `1`.
    * `day` *(Number, optional)*: Day of month (1-31). Defaults to `1`.
    * `hour` *(Number, optional)*: Hour (0-23). Defaults to `0`.
    * `minute` *(Number, optional)*: Minute (0-59). Defaults to `0`.
    * `second` *(Number, optional)*: Second (0-59). Defaults to `0`.

```kyro
var datetime = use("lib:datetime");

var start_of_year = datetime.DateTime(2024);
echo start_of_year; // "2024-01-01 00:00:00"
```

| Member | Description |
| :--- | :--- |
| `year`, `month`, `day`, `hour`, `minute`, `second` | The parts of the date and time. |

#### is_leap_year

```kyro
is_leap_year()
```

Checks if the `DateTime` instance falls within a leap year.

* **Returns:** *(Bool)* `true` if a leap year, otherwise `false`.

```kyro
var datetime = use("lib:datetime");

var dt = datetime.DateTime(2024, 2, 29);
echo dt.is_leap_year(); // true
```

#### `__add__`

```kyro
__add__(timedelta)
```

Overloads the binary `+` operator to return a new `DateTime` instance shifted by a `TimeDelta` duration. Throws `TypeError` if operand is not a `TimeDelta`.

* **Parameters:**
    * `timedelta` *(TimeDelta)*: A `TimeDelta` instance specifying the shift.
* **Returns:** *(DateTime)* A recalculated `DateTime` instance.

```kyro
var datetime = use("lib:datetime");

var now = datetime.now();
var delta = datetime.TimeDelta(days = 7);

var next_week = now + delta; // Overloaded + operator
echo next_week;
```

#### `__str__`

```kyro
__str__()
```

Returns the standard string representation formatted as `"%Y-%m-%d %H:%M:%S"`.

* **Returns:** *(String)* The formatted string.

```kyro
var datetime = use("lib:datetime");

var dt = datetime.DateTime(2024, month = 5, day = 15, hour = 9);
echo dt; // "2024-05-15 09:00:00"
```
