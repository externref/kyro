use super::{
    super::native::{Arguments, Native, Object, Param, Result},
    MAX_SIZE,
};
use crate::interpreter::{interpreter::Interpreter, value::Value};
use fontdue::{Font, FontSettings, LineMetrics};
use image::{DynamicImage, ImageFormat, ImageReader, RgbaImage};
use std::{cell::RefCell, rc::Rc};
use tiny_skia::{
    Color, ColorU8, FillRule, FilterQuality, IntRect, LineCap, Paint, Path, PathBuilder, Pixmap,
    PixmapPaint, PremultipliedColorU8, Rect, Stroke, Transform,
};

const FONT: &[u8] = include_bytes!("Go-Regular.ttf");
const MAX_TEXT_SIZE: f64 = 1000.0;
// how far the control points of a curve are from its ends to look like a quarter circle
const QUARTER_CIRCLE: f32 = 0.552_284_8;

const WHITE: Param = ("color", Some(|| Value::String("white".to_string())));
const TEXT_SIZE: Param = ("size", Some(|| Value::Number(16.0)));
const OUTLINE: Param = ("outline", Some(|| Value::Number(0.0)));

const COLORS: &[(&str, [u8; 3])] = &[
    ("black", [0, 0, 0]),
    ("white", [255, 255, 255]),
    ("gray", [128, 128, 128]),
    ("silver", [192, 192, 192]),
    ("red", [255, 0, 0]),
    ("orange", [255, 165, 0]),
    ("yellow", [255, 255, 0]),
    ("lime", [0, 255, 0]),
    ("green", [0, 128, 0]),
    ("teal", [0, 128, 128]),
    ("cyan", [0, 255, 255]),
    ("blue", [0, 0, 255]),
    ("navy", [0, 0, 128]),
    ("purple", [128, 0, 128]),
    ("magenta", [255, 0, 255]),
    ("pink", [255, 192, 203]),
    ("brown", [165, 42, 42]),
];

thread_local! {
    static DEFAULT_FONT: Font =
        Font::from_bytes(FONT, FontSettings::default()).expect("the built-in font is valid");
}

pub struct Surface(RefCell<Pixmap>);

impl Surface {
    pub fn new(width: u32, height: u32) -> Rc<Self> {
        let pixmap = Pixmap::new(width, height).expect("the size was checked");
        Rc::new(Self(RefCell::new(pixmap)))
    }

    pub fn load(path: &str) -> std::result::Result<Rc<Self>, String> {
        let reader = ImageReader::open(path).map_err(|e| e.to_string())?;
        let reader = reader.with_guessed_format().map_err(|e| e.to_string())?;
        let image = reader.decode().map_err(|e| e.to_string())?.into_rgba8();
        let (width, height) = image.dimensions();
        if width.max(height) > MAX_SIZE {
            return Err(format!("it is larger than {MAX_SIZE} pixels"));
        }
        let surface = Self::new(width, height);
        let mut pixmap = surface.0.borrow_mut();
        for (target, source) in pixmap.pixels_mut().iter_mut().zip(image.pixels()) {
            let [r, g, b, a] = source.0;
            *target = ColorU8::from_rgba(r, g, b, a).premultiply();
        }
        drop(pixmap);
        Ok(surface)
    }

    pub fn into_image(self: Rc<Self>) -> Value {
        self.methods()
            .build("Image", Some("A picture that can be drawn and drawn on."))
    }

    pub fn methods(self: Rc<Self>) -> Object {
        let (width, height) = self.size();
        Object::new()
            .field("width", Value::Number(width.into()))
            .field("height", Value::Number(height.into()))
            .method(
                "clear",
                &[("color", Some(|| Value::String("black".to_string())))],
                self.clone(),
                clear,
            )
            .method(
                "rect",
                &[
                    ("x", None),
                    ("y", None),
                    ("width", None),
                    ("height", None),
                    WHITE,
                    OUTLINE,
                    ("radius", Some(|| Value::Number(0.0))),
                ],
                self.clone(),
                rect,
            )
            .method(
                "circle",
                &[("x", None), ("y", None), ("radius", None), WHITE, OUTLINE],
                self.clone(),
                circle,
            )
            .method(
                "line",
                &[
                    ("x1", None),
                    ("y1", None),
                    ("x2", None),
                    ("y2", None),
                    WHITE,
                    ("width", Some(|| Value::Number(1.0))),
                ],
                self.clone(),
                line,
            )
            .method(
                "polygon",
                &[("points", None), WHITE, OUTLINE],
                self.clone(),
                polygon,
            )
            .method(
                "text",
                &[("text", None), ("x", None), ("y", None), WHITE, TEXT_SIZE],
                self.clone(),
                text,
            )
            .method(
                "text_width",
                &[("text", None), TEXT_SIZE],
                self.clone(),
                text_width,
            )
            .method(
                "draw",
                &[
                    ("image", None),
                    ("x", None),
                    ("y", None),
                    ("width", Some(|| Value::Nil)),
                    ("height", Some(|| Value::Nil)),
                    ("angle", Some(|| Value::Number(0.0))),
                ],
                self.clone(),
                draw,
            )
            .method(
                "crop",
                &[("x", None), ("y", None), ("width", None), ("height", None)],
                self.clone(),
                crop,
            )
            .method("pixel", &[("x", None), ("y", None)], self.clone(), pixel)
            .method("save", &[("path", None)], self, save)
    }

    pub fn size(&self) -> (u32, u32) {
        let pixmap = self.0.borrow();
        (pixmap.width(), pixmap.height())
    }

    pub fn copy_to(&self, buffer: &mut [u32], scale: usize) {
        let pixmap = self.0.borrow();
        let width = pixmap.width() as usize;
        let rows = pixmap.pixels().chunks_exact(width);
        for (row, lines) in rows.zip(buffer.chunks_exact_mut(width * scale * scale)) {
            let (first, others) = lines.split_at_mut(width * scale);
            for (pixel, block) in row.iter().zip(first.chunks_exact_mut(scale)) {
                block.fill(u32::from_be_bytes([
                    0,
                    pixel.red(),
                    pixel.green(),
                    pixel.blue(),
                ]));
            }
            for line in others.chunks_exact_mut(width * scale) {
                line.copy_from_slice(first);
            }
        }
    }

    fn of(value: &Value) -> Option<Rc<Self>> {
        let Value::Instance(instance) = value else {
            return None;
        };
        let Some(Value::Callable(method)) = instance.borrow().fields.get("crop").cloned() else {
            return None;
        };
        let method = method.as_any()?.downcast_ref::<Native<Rc<Self>>>()?;
        Some(method.target.clone())
    }

    fn paint(&self, path: Option<Path>, color: Color, stroke: Option<Stroke>, rule: FillRule) {
        // shapes without a size have no path
        let Some(path) = path else {
            return;
        };
        let mut paint = Paint::default();
        paint.set_color(color);
        let mut pixmap = self.0.borrow_mut();
        let transform = Transform::identity();
        match stroke {
            Some(stroke) => pixmap.stroke_path(&path, &paint, &stroke, transform, None),
            None => pixmap.fill_path(&path, &paint, rule, transform, None),
        }
    }
}

fn outline(width: f32) -> Option<Stroke> {
    (width > 0.0).then(|| Stroke {
        width,
        ..Stroke::default()
    })
}

fn color(i: &Interpreter, a: &mut Arguments) -> Result<Color> {
    let value = a.next();
    let channels = match &value {
        Value::String(text) => parse_color(text),
        Value::List(list) => {
            let list = list.borrow();
            let channel = |value: &Value| match value {
                Value::Number(n) if (0.0..=255.0).contains(n) => Some(n.round() as u8),
                _ => None,
            };
            let channels: Option<Vec<u8>> = list.iter().map(channel).collect();
            match channels.as_deref() {
                Some(&[r, g, b]) => Some([r, g, b, 255]),
                Some(&[r, g, b, a]) => Some([r, g, b, a]),
                _ => None,
            }
        }
        _ => return Err(a.error(i, "TypeError", "a string or a list of numbers")),
    };
    let expected =
        "a name such as \"red\", a code such as \"#ff8800\", or a list such as [255, 136, 0]";
    let [r, g, b, alpha] = channels.ok_or_else(|| a.error(i, "ValueError", expected))?;
    Ok(Color::from_rgba8(r, g, b, alpha))
}

fn parse_color(text: &str) -> Option<[u8; 4]> {
    let Some(code) = text.strip_prefix('#') else {
        let (_, [r, g, b]) = COLORS
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(text))?;
        return Some([*r, *g, *b, 255]);
    };
    if !code.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(code, 16).ok()?;
    match code.len() {
        3 => {
            let digit = |shift: u32| (value >> shift & 15) as u8 * 17;
            Some([digit(8), digit(4), digit(0), 255])
        }
        6 => Some((value << 8 | 255).to_be_bytes()),
        8 => Some(value.to_be_bytes()),
        _ => None,
    }
}

fn clear(surface: &Rc<Surface>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let color = color(i, &mut a)?;
    surface.0.borrow_mut().fill(color);
    Ok(Value::Nil)
}

fn rect(surface: &Rc<Surface>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let (x, y) = (a.float(i)?, a.float(i)?);
    let (width, height) = (a.float(i)?, a.float(i)?);
    let color = color(i, &mut a)?;
    let (line, radius) = (a.float(i)?.max(0.0), a.float(i)?);
    let shape = |inset: f32| {
        let (width, height) = (width - inset * 2.0, height - inset * 2.0);
        let rect = Rect::from_xywh(x + inset, y + inset, width, height)?;
        round_rect(rect, radius - inset)
    };
    let mut path = PathBuilder::new();
    if let Some(outside) = shape(0.0) {
        path.push_path(&outside);
        // the outline is what is left without the inside, which keeps its corners sharp
        if let Some(inside) = shape(line).filter(|_| line > 0.0) {
            path.push_path(&inside);
        }
    }
    surface.paint(path.finish(), color, None, FillRule::EvenOdd);
    Ok(Value::Nil)
}

fn round_rect(rect: Rect, radius: f32) -> Option<Path> {
    let radius = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    if radius <= 0.0 {
        return Some(PathBuilder::from_rect(rect));
    }
    let (left, top, right, bottom) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let rest = radius * (1.0 - QUARTER_CIRCLE);
    let mut path = PathBuilder::new();
    path.move_to(left + radius, top);
    path.line_to(right - radius, top);
    path.cubic_to(right - rest, top, right, top + rest, right, top + radius);
    path.line_to(right, bottom - radius);
    path.cubic_to(
        right,
        bottom - rest,
        right - rest,
        bottom,
        right - radius,
        bottom,
    );
    path.line_to(left + radius, bottom);
    path.cubic_to(
        left + rest,
        bottom,
        left,
        bottom - rest,
        left,
        bottom - radius,
    );
    path.line_to(left, top + radius);
    path.cubic_to(left, top + rest, left + rest, top, left + radius, top);
    path.close();
    path.finish()
}

fn circle(surface: &Rc<Surface>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let (x, y, radius) = (a.float(i)?, a.float(i)?, a.float(i)?);
    let color = color(i, &mut a)?;
    let line = a.float(i)?.max(0.0);
    let path = PathBuilder::from_circle(x, y, radius - line / 2.0);
    surface.paint(path, color, outline(line), FillRule::Winding);
    Ok(Value::Nil)
}

fn line(surface: &Rc<Surface>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let (x1, y1, x2, y2) = (a.float(i)?, a.float(i)?, a.float(i)?, a.float(i)?);
    let color = color(i, &mut a)?;
    let width = a.float(i)?;
    // a line of an odd width is only sharp if it goes through the middle of pixels
    let offset = if width.round() % 2.0 == 1.0 { 0.5 } else { 0.0 };
    let mut path = PathBuilder::new();
    path.move_to(x1 + offset, y1 + offset);
    path.line_to(x2 + offset, y2 + offset);
    let stroke = outline(width).map(|stroke| Stroke {
        line_cap: if width > 2.0 {
            LineCap::Round
        } else {
            LineCap::Square
        },
        ..stroke
    });
    if stroke.is_some() {
        surface.paint(path.finish(), color, stroke, FillRule::Winding);
    }
    Ok(Value::Nil)
}

fn polygon(surface: &Rc<Surface>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let points = match a.next() {
        Value::List(list) => list.borrow().iter().map(point).collect(),
        _ => None,
    };
    let points: Vec<_> = points
        .filter(|points: &Vec<_>| points.len() > 2)
        .ok_or_else(|| a.error(i, "TypeError", "a list of three or more [x, y] points"))?;
    let color = color(i, &mut a)?;
    let line = a.float(i)?;

    let mut path = PathBuilder::new();
    path.move_to(points[0].0, points[0].1);
    for (x, y) in &points[1..] {
        path.line_to(*x, *y);
    }
    path.close();
    surface.paint(path.finish(), color, outline(line), FillRule::Winding);
    Ok(Value::Nil)
}

fn point(value: &Value) -> Option<(f32, f32)> {
    let Value::List(point) = value else {
        return None;
    };
    match point.borrow().as_slice() {
        [Value::Number(x), Value::Number(y)] if x.is_finite() && y.is_finite() => {
            Some((*x as f32, *y as f32))
        }
        _ => None,
    }
}

fn text_size(i: &Interpreter, a: &mut Arguments) -> Result<f32> {
    let size = a.float(i)?;
    if size <= 0.0 || f64::from(size) > MAX_TEXT_SIZE {
        let expected = format!("above 0 and at most {MAX_TEXT_SIZE}");
        return Err(a.error(i, "ValueError", &expected));
    }
    Ok(size)
}

fn text(surface: &Rc<Surface>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let text = i.stringify(&a.next());
    let (x, y) = (a.float(i)?, a.float(i)?);
    let color = color(i, &mut a)?;
    let size = text_size(i, &mut a)?;
    let mut pixmap = surface.0.borrow_mut();
    DEFAULT_FONT.with(|font| {
        let LineMetrics {
            ascent,
            new_line_size,
            ..
        } = line_metrics(font, size);
        for (index, line) in text.lines().enumerate() {
            let baseline = y + ascent + new_line_size * index as f32;
            each_glyph(font, line, size, |letter, offset| {
                let (metrics, coverage) = font.rasterize(letter, size);
                let left = (x + offset).round() + metrics.xmin as f32;
                let top = baseline.round() - (metrics.height as i32 + metrics.ymin) as f32;
                blend(&mut pixmap, &coverage, metrics.width, left, top, color);
            });
        }
    });
    Ok(Value::Nil)
}

fn text_width(_: &Rc<Surface>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let text = i.stringify(&a.next());
    let size = text_size(i, &mut a)?;
    let width = DEFAULT_FONT.with(|font| {
        let widths = text
            .lines()
            .map(|line| each_glyph(font, line, size, |_, _| ()));
        widths.fold(0.0, f32::max)
    });
    Ok(Value::Number(width.ceil().into()))
}

fn line_metrics(font: &Font, size: f32) -> LineMetrics {
    font.horizontal_line_metrics(size)
        .expect("the built-in font is horizontal")
}

fn each_glyph(font: &Font, line: &str, size: f32, mut action: impl FnMut(char, f32)) -> f32 {
    let mut x = 0.0;
    let mut previous = None;
    for letter in line.chars() {
        if letter == '\t' {
            x += font.metrics(' ', size).advance_width * 4.0;
            previous = None;
            continue;
        }
        let kern = previous.and_then(|previous| font.horizontal_kern(previous, letter, size));
        x += kern.unwrap_or(0.0);
        action(letter, x);
        x += font.metrics(letter, size).advance_width;
        previous = Some(letter);
    }
    x
}

fn blend(pixmap: &mut Pixmap, coverage: &[u8], width: usize, left: f32, top: f32, color: Color) {
    if width == 0 {
        return;
    }
    let (columns, rows) = (i64::from(pixmap.width()), i64::from(pixmap.height()));
    let (left, top) = (left as i64, top as i64);
    let color = color.premultiply().to_color_u8();
    let pixels = pixmap.pixels_mut();
    for (row, line) in coverage.chunks_exact(width).enumerate() {
        let y = top.saturating_add(row as i64);
        if !(0..rows).contains(&y) {
            continue;
        }
        for (column, &amount) in line.iter().enumerate() {
            let x = left.saturating_add(column as i64);
            if amount == 0 || !(0..columns).contains(&x) {
                continue;
            }
            let pixel = &mut pixels[(y * columns + x) as usize];
            let part = |value: u8, amount: u32| (u32::from(value) * amount + 127) / 255;
            let amount = u32::from(amount);
            let alpha = part(color.alpha(), amount);
            let mix = |new: u8, old: u8| (part(new, amount) + part(old, 255 - alpha)).min(255);
            let alpha = mix(color.alpha(), pixel.alpha());
            // rounding could make a channel larger than the alpha, which isn't valid
            let channel = |new: u8, old: u8| mix(new, old).min(alpha) as u8;
            *pixel = PremultipliedColorU8::from_rgba(
                channel(color.red(), pixel.red()),
                channel(color.green(), pixel.green()),
                channel(color.blue(), pixel.blue()),
                alpha as u8,
            )
            .expect("channels are at most the alpha");
        }
    }
}

fn draw(surface: &Rc<Surface>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let image = Surface::of(&a.next()).ok_or_else(|| a.error(i, "TypeError", "an image"))?;
    let (x, y) = (a.float(i)?, a.float(i)?);
    let (width, height) = (a.optional_float(i)?, a.optional_float(i)?);
    let angle = a.float(i)?;

    let (columns, rows) = image.size();
    let (columns, rows) = (columns as f32, rows as f32);
    let (width, height) = match (width, height) {
        (Some(width), Some(height)) => (width, height),
        (Some(width), None) => (width, rows * width.abs() / columns),
        (None, Some(height)) => (columns * height.abs() / rows, height),
        (None, None) => (columns, rows),
    };
    if width == 0.0 || height == 0.0 {
        return Ok(Value::Nil);
    }

    let (scale_x, scale_y) = (width / columns, height / rows);
    let (sin, cos) = if angle % 360.0 == 0.0 {
        (0.0, 1.0)
    } else {
        angle.to_radians().sin_cos()
    };
    let (sx, ky, kx, sy) = (cos * scale_x, sin * scale_x, -sin * scale_y, cos * scale_y);
    let middle_x = x + width.abs() / 2.0;
    let middle_y = y + height.abs() / 2.0;
    let transform = Transform::from_row(
        sx,
        ky,
        kx,
        sy,
        middle_x - (sx * columns + kx * rows) / 2.0,
        middle_y - (ky * columns + sy * rows) / 2.0,
    );
    let is_sharp = |scale: f32| scale.abs() > 1.0 || scale.abs() == 1.0 && sin == 0.0;
    let paint = PixmapPaint {
        quality: if is_sharp(scale_x) && is_sharp(scale_y) {
            FilterQuality::Nearest
        } else {
            FilterQuality::Bilinear
        },
        ..PixmapPaint::default()
    };

    if Rc::ptr_eq(surface, &image) {
        let copy = image.0.borrow().clone();
        let mut pixmap = surface.0.borrow_mut();
        pixmap.draw_pixmap(0, 0, copy.as_ref(), &paint, transform, None);
    } else {
        let source = image.0.borrow();
        let mut pixmap = surface.0.borrow_mut();
        pixmap.draw_pixmap(0, 0, source.as_ref(), &paint, transform, None);
    }
    Ok(Value::Nil)
}

fn crop(surface: &Rc<Surface>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let (x, y) = (a.integer(i, 0, MAX_SIZE)?, a.integer(i, 0, MAX_SIZE)?);
    let (width, height) = (a.integer(i, 1, MAX_SIZE)?, a.integer(i, 1, MAX_SIZE)?);
    let (columns, rows) = surface.size();
    if x + width > columns || y + height > rows {
        let message = format!("The part isn't inside of the image, which is {columns}x{rows}.");
        return Err(i.raise_error("ValueError", &message, i.current_token()));
    }
    let part = IntRect::from_xywh(x as i32, y as i32, width, height)
        .and_then(|part| surface.0.borrow().clone_rect(part))
        .expect("the part was checked");
    Ok(Rc::new(Surface(RefCell::new(part))).into_image())
}

fn pixel(surface: &Rc<Surface>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let (x, y) = (a.float(i)?.floor(), a.float(i)?.floor());
    let (width, height) = surface.size();
    if x < 0.0 || y < 0.0 || x >= width as f32 || y >= height as f32 {
        return Ok(Value::Nil);
    }
    let Some(pixel) = surface.0.borrow().pixel(x as u32, y as u32) else {
        return Ok(Value::Nil);
    };
    let color = pixel.demultiply();
    let mut code = format!(
        "#{:02x}{:02x}{:02x}",
        color.red(),
        color.green(),
        color.blue()
    );
    if !color.is_opaque() {
        code += &format!("{:02x}", color.alpha());
    }
    Ok(Value::String(code))
}

fn save(surface: &Rc<Surface>, i: &mut Interpreter, mut a: Arguments) -> Result<Value> {
    let path = a.string(i)?;
    let format = match ImageFormat::from_path(&path) {
        Ok(
            format @ (ImageFormat::Png
            | ImageFormat::Jpeg
            | ImageFormat::Bmp
            | ImageFormat::Gif
            | ImageFormat::WebP),
        ) => format,
        _ => {
            let expected = "a path that ends with .png, .jpg, .bmp, .gif or .webp";
            return Err(a.error(i, "ValueError", expected));
        }
    };
    let (width, height) = surface.size();
    let bytes = surface.0.borrow().clone().take_demultiplied();
    let image = RgbaImage::from_raw(width, height, bytes).expect("the size is the same");
    let mut image = DynamicImage::from(image);
    if format == ImageFormat::Jpeg {
        image = image.into_rgb8().into();
    }
    image.save_with_format(&path, format).map_err(|e| {
        let message = format!("Failed to save '{path}': {e}.");
        i.raise_error("IOError", &message, i.current_token())
    })?;
    Ok(Value::Nil)
}
