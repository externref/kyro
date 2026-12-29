---
title: canvas
---

This module opens a window to draw in, reads the keyboard and mouse, and plays sounds. It is made for small games, animations and pictures.

**Include using**

```kyro
var canvas = use("std:canvas");
```

This ball follows the arrow keys:

```kyro
var canvas = use("std:canvas");

var window = canvas.open("Ball", 640, 480);
var x = 320;
var y = 240;

while (window.update()) {
    var step = 300 * window.delta();
    if (window.is_down("left")) { x -= step; }
    if (window.is_down("right")) { x += step; }
    if (window.is_down("up")) { y -= step; }
    if (window.is_down("down")) { y += step; }
    if (window.was_pressed("escape")) { window.close(); }

    window.clear("navy");
    window.circle(x, y, 20, "orange");
    window.text("Use the arrow keys", 10, 10);
}
```

The loop runs once for each frame. `update()` shows what was drawn, waits until it is time for the next frame, and gives `false` when the window is closed.

---

## Functions

### open

```kyro
open(title, width, height, scale = 1, fps = 60)
```

Opens a window. Throws `IOError` if that fails, such as on a server without a screen. The result is a [`Window`](#window).

* **Parameters:**
    * `title` *(String)*: The text at the top of the window.
    * `width` *(Number)*: The width of the drawing in pixels.
    * `height` *(Number)*: The height of the drawing in pixels.
    * `scale` *(Number, optional)*: How many times larger to show each pixel, as a whole number. Use it for pixel art.
    * `fps` *(Number, optional)*: The most frames to show per second.

### create

```kyro
create(width, height)
```

Creates an empty, transparent image. No window is needed, so this can also make picture files. The result is an [`Image`](#image).

* **Parameters:**
    * `width` *(Number)*: The width in pixels, up to 8192.
    * `height` *(Number)*: The height in pixels, up to 8192.

### load

```kyro
load(path)
```

Reads a PNG, JPEG, GIF, BMP or WebP file. Only the first frame of an animation is used. Throws `IOError` if that fails. The result is an [`Image`](#image).

* **Parameters:**
    * `path` *(String)*: The path of the file.

### sound

```kyro
sound(path)
```

Reads a WAV, MP3, OGG or FLAC file. Throws `IOError` if that fails. The result is a [`Sound`](#sound_1).

* **Parameters:**
    * `path` *(String)*: The path of the file.

---

## Image

A picture that can be drawn and drawn on. Positions start at the top left corner, and `y` grows downwards. Whatever is outside of the image is left out.

| Member | Description |
| :--- | :--- |
| `width` | The width in pixels |
| `height` | The height in pixels |
| `clear(color = "black")` | Fills everything with one color |
| `rect(x, y, width, height, color = "white", outline = 0, radius = 0)` | Draws a rectangle. `radius` makes its corners round |
| `circle(x, y, radius, color = "white", outline = 0)` | Draws a circle around a point |
| `line(x1, y1, x2, y2, color = "white", width = 1)` | Draws a line between two points |
| `polygon(points, color = "white", outline = 0)` | Draws a shape with a list of `[x, y]` corners |
| `text(text, x, y, color = "white", size = 16)` | Writes text, with its top left corner at a point. Any value can be written |
| `text_width(text, size = 16)` | Gives the width that a text would have, such as to center it |
| `draw(image, x, y, width = nil, height = nil, angle = 0)` | Draws another image, with its top left corner at a point |
| `crop(x, y, width, height)` | Copies a part into a new `Image`, such as one picture of a sprite sheet |
| `pixel(x, y)` | Gives the color of a pixel, such as `"#ff8800"`, or `nil` outside of the image. If it is transparent, two more digits follow |
| `save(path)` | Writes a PNG, JPEG, GIF, BMP or WebP file, depending on the end of the path |

Shapes are filled, unless `outline` gives the width of a line to draw instead.

```kyro
var image = canvas.create(200, 100);
image.clear("#202040");
image.rect(10, 10, 80, 80, "teal", radius = 12);
image.circle(150, 50, 30, [255, 136, 0], outline = 4);
image.polygon([[50, 25], [70, 70], [30, 70]], "white");
echo image.pixel(50, 80); // #008080
image.save("shapes.png");
```

### Colors

| Kind | Example |
| :--- | :--- |
| Name | `black`, `white`, `gray`, `silver`, `red`, `orange`, `yellow`, `lime`, `green`, `teal`, `cyan`, `blue`, `navy`, `purple`, `magenta`, `pink`, `brown` |
| Code | `"#f80"`, `"#ff8800"`, or `"#ff880080"` to make it half transparent |
| List | `[255, 136, 0]`, or `[255, 136, 0, 128]` to make it half transparent |

### Size and Rotation

`draw()` keeps the proportions of the image if only one of `width` and `height` is given. A negative one flips the image. `angle` turns it clockwise around its middle, in degrees.

```kyro
var arrow = canvas.create(2, 1);
arrow.rect(0, 0, 1, 1, "red");
arrow.rect(1, 0, 1, 1, "blue");

var picture = canvas.create(40, 20);
picture.draw(arrow, 0, 0, width = 40);
echo picture.pixel(5, 5);  // #ff0000
picture.draw(arrow, 0, 0, width = -40);
echo picture.pixel(5, 5);  // #0000ff
```

---

## Window

A window to draw in. It has everything that an [`Image`](#image) has, and also:

| Member | Description |
| :--- | :--- |
| `update()` | Shows what was drawn, waits for the next frame and reads the keyboard and mouse. Gives `false` if the window is closed |
| `delta()` | Gives the seconds since the last frame. Multiply speeds by it, so that things move equally fast on every computer |
| `is_down(key)` | Whether a key or mouse button is held down |
| `was_pressed(key)` | Whether a key or mouse button went down in this frame, so that holding it only counts once |
| `mouse()` | Gives a dictionary with the position `x` and `y` of the mouse, and `scroll`, which is above 0 when the wheel is turned up |
| `typed()` | Gives the text that was typed since the last frame |
| `set_title(title)` | Changes the text at the top of the window |
| `close()` | Closes the window |

What was drawn stays until something is drawn over it, so most games start each frame with `clear()`.

### Keys

| Keys | Names |
| :--- | :--- |
| Letters and digits | `a` to `z`, `0` to `9` |
| Arrows | `left`, `right`, `up`, `down` |
| Special keys | `space`, `enter`, `escape`, `tab`, `backspace`, `delete`, `insert`, `home`, `end`, `page_up`, `page_down`, `shift`, `ctrl`, `alt`, `f1` to `f12` |
| Symbols | The symbol itself, such as `-` or `/` |
| Mouse | `mouse_left`, `mouse_right`, `mouse_middle` |

Any other name throws `ValueError`. To let someone write text, use `typed()`, which knows about capital letters and keyboard layouts.

### Other Tasks

`update()` isn't async, so other tasks wait for it. Let them run once per frame with [`std:task`](./task.md):

```kyro
while (window.update()) {
    await task.sleep(0);
    window.clear();
}
```

---

## Sound

A sound that can be played. On a computer without speakers, nothing happens.

| Member | Description |
| :--- | :--- |
| `play(volume = 1, loop = false)` | Starts the sound and doesn't wait for it. A sound can be played again before it ends, and both are heard |
| `stop()` | Stops the sound, wherever it is being played |
| `is_playing()` | Whether the sound can be heard right now |

Keep a sound that loops in a variable, because it stops when nothing uses it any more. All sounds stop when the script ends.

---

## A Game

Catch the coins with the mouse:

```kyro
var canvas = use("std:canvas");
var crypto = use("std:crypto");

var window = canvas.open("Coins", 480, 360);
var coin = {"x": 240, "y": 0};
var score = 0;
var missed = 0;

while (window.update()) {
    var paddle = window.mouse()["x"];
    coin["y"] += (150 + score * 10) * window.delta();

    var is_caught = coin["y"] > 330 and (coin["x"] - paddle).abs() < 45;
    if (is_caught) { score += 1; }
    if (is_caught or coin["y"] > 360) {
        if (!is_caught) { missed += 1; }
        coin = {"x": crypto.random_integer(20, 460), "y": 0};
    }

    window.clear("#101820");
    window.circle(coin["x"], coin["y"], 10, "yellow");
    window.rect(paddle - 40, 335, 80, 10, "cyan", radius = 5);
    window.text("Score ${score}   Missed ${missed}", 12, 10, size = 20);
}
```

---

## Notes

* Pictures and sounds aren't part of [executables](../executables.md), so put the files next to them.
* On Linux, building Kyro needs the ALSA headers, such as `libasound2-dev`. To leave out this module, use `cargo build --release --no-default-features`.
* Text is written in [Go Regular](https://go.dev/blog/go-fonts), which has Latin, Greek and Cyrillic letters. Its license is in `src/stdlib/canvas/Go-Regular.txt`.
