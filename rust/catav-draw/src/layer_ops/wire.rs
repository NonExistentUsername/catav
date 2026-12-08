//! The byte layout, both ways: the [`Writer`] the differ encodes with, and [`decode`].

use super::{
    FORMAT_VERSION, LayerKind, Op, OpAnimation, OpGradient, OpShadow, OpStroke, OpText, align_byte,
    code, font_byte, frame, rgba,
};
use crate::display_list::{Align, Animation, FontKind, Paint, Shadow, Stroke, TextRun};
use std::fmt;
use tiny_skia::{Path, PathSegment, Transform};

// Encoding.

/// The stream's encoder.
pub(super) struct Writer<'a>(pub(super) &'a mut Vec<u8>);

impl Writer<'_> {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }

    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    fn f32(&mut self, v: f32) {
        debug_assert!(
            v.is_finite(),
            "the op stream carries only finite numbers: the Mac's reader refuses a frame with a NaN or infinity"
        );
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    fn f32s(&mut self, vs: &[f32]) {
        for &v in vs {
            self.f32(v);
        }
    }

    fn f64(&mut self, v: f64) {
        debug_assert!(
            v.is_finite(),
            "the op stream carries only finite numbers: the Mac's reader refuses a frame with a NaN or infinity"
        );
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    pub(super) fn op(&mut self, code: u8, handle: u32) {
        self.u8(code);
        self.u32(handle);
    }

    fn path(&mut self, p: &Path) {
        self.u32(p.len() as u32);
        for s in p.segments() {
            match s {
                PathSegment::MoveTo(a) => {
                    self.u8(0);
                    self.f32s(&[a.x, a.y]);
                }
                PathSegment::LineTo(a) => {
                    self.u8(1);
                    self.f32s(&[a.x, a.y]);
                }
                PathSegment::QuadTo(a, b) => {
                    self.u8(2);
                    self.f32s(&[a.x, a.y, b.x, b.y]);
                }
                PathSegment::CubicTo(a, b, c) => {
                    self.u8(3);
                    self.f32s(&[a.x, a.y, b.x, b.y, c.x, c.y]);
                }
                PathSegment::Close => self.u8(4),
            }
        }
    }

    pub(super) fn create(&mut self, h: u32, kind: LayerKind) {
        self.op(code::CREATE, h);
        self.u8(kind as u8);
    }

    pub(super) fn children(&mut self, h: u32, children: impl ExactSizeIterator<Item = u32>) {
        self.op(code::CHILDREN, h);
        self.u32(children.len() as u32);
        for c in children {
            self.u32(c);
        }
    }

    pub(super) fn mask(&mut self, h: u32, container: u32) {
        self.op(code::MASK, h);
        self.u32(container);
    }

    pub(super) fn transform(&mut self, h: u32, t: &Transform) {
        self.op(code::TRANSFORM, h);
        self.affine(t);
    }

    /// `a b c d tx ty`.
    fn affine(&mut self, t: &Transform) {
        self.f32s(&[t.sx, t.ky, t.kx, t.sy, t.tx, t.ty]);
    }

    pub(super) fn animate(&mut self, h: u32, a: &Animation) {
        self.op(code::ANIMATE, h);
        self.f64(a.began);
        self.f64(a.duration);
        self.u8(a.ease_out as u8);
        self.u32(a.transform_keys.len() as u32);
        for (at, t) in &a.transform_keys {
            self.f32(*at as f32);
            self.affine(t);
        }
        self.u32(a.opacity_keys.len() as u32);
        for &(at, o) in &a.opacity_keys {
            self.f32s(&[at as f32, o]);
        }
    }

    pub(super) fn opacity(&mut self, h: u32, o: f32) {
        self.op(code::OPACITY, h);
        self.f32(o);
    }

    pub(super) fn path_op(&mut self, h: u32, p: &Path) {
        self.op(code::PATH, h);
        self.path(p);
    }

    pub(super) fn fill(&mut self, h: u32, fill: Option<&Paint>) {
        self.op(code::FILL, h);
        match fill {
            Some(Paint::Solid(c)) => {
                self.u8(1);
                self.f32s(&rgba(*c));
            }
            _ => self.u8(0),
        }
    }

    pub(super) fn stroke(&mut self, h: u32, stroke: Option<&Stroke>) {
        self.op(code::STROKE, h);
        let Some(s) = stroke else {
            self.u8(0);
            return;
        };
        self.u8(1);
        self.f32(s.width);
        self.f32s(&rgba(s.color));
        let dash = s.dash.as_deref().unwrap_or_default();
        self.u32(dash.len() as u32);
        self.f32s(dash);
    }

    pub(super) fn gradient(&mut self, h: u32, paint: &Paint) {
        let Paint::Linear {
            start,
            end,
            stops,
            unit_frame,
        } = paint
        else {
            return;
        };
        self.op(code::GRADIENT, h);
        self.f32s(&[start.x as f32, start.y as f32, end.x as f32, end.y as f32]);
        self.u32(stops.len() as u32);
        for &(at, c) in stops {
            self.f32s(&rgba(c));
            self.f32(at);
        }
        self.f32s(&frame(*unit_frame));
    }

    pub(super) fn shadow(&mut self, h: u32, shadow: Option<&Shadow>) {
        self.op(code::SHADOW, h);
        let Some(s) = shadow else {
            self.u8(0);
            return;
        };
        self.u8(1);
        self.f32s(&rgba(s.color));
        self.f32s(&[s.opacity, s.radius, s.offset.dx as f32, s.offset.dy as f32]);
        match &s.path {
            None => self.u8(0),
            Some(p) => {
                self.u8(1);
                self.path(p);
            }
        }
    }

    pub(super) fn text(&mut self, h: u32, run: &TextRun) {
        self.op(code::TEXT, h);
        self.u32(run.text.len() as u32);
        self.0.extend_from_slice(run.text.as_bytes());
        self.u8(font_byte(run.font));
        self.f32s(&[run.size, run.weight]);
        self.f32s(&rgba(run.color));
        self.f32s(&frame(run.frame));
        self.u8(align_byte(run.align));
        self.u8(run.upright as u8);
    }
}

// Decoding.

/// Why a stream couldn't be decoded, or an op couldn't be applied to an
/// [`OpTree`](super::OpTree).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DecodeError {
    /// The stream ends inside an op, or before `EndFrame`.
    Truncated,
    /// The stream doesn't start with [`FORMAT_VERSION`].
    Version(u8),
    /// An op code outside the table.
    UnknownOp(u8),
    /// A byte none of its field's values: a layer kind, path tag, font, alignment or flag.
    BadValue { op: u8, value: u8 },
    /// A `Text` string that isn't UTF-8.
    NotUtf8,
    /// An `Animate` whose start isn't finite, whose duration isn't finite and positive, or one
    /// of whose key lists doesn't ascend within 0 … 1.
    BadAnimation,
    /// Bytes after `EndFrame`.
    TrailingBytes,
    /// An op names a handle that doesn't exist (applying).
    UnknownHandle(u32),
    /// `Create` names a handle that exists (applying).
    HandleInUse(u32),
    /// An op the layer's kind doesn't take: a `Path` on a group, anything but `Children` on the
    /// canvas, the canvas as a child or mask (applying).
    WrongKind { op: u8, handle: u32 },
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::Truncated => write!(f, "the stream ends early"),
            DecodeError::Version(v) => write!(f, "format version {v}, not {FORMAT_VERSION}"),
            DecodeError::UnknownOp(c) => write!(f, "unknown op {c}"),
            DecodeError::BadValue { op, value } => write!(f, "op {op}: bad value {value}"),
            DecodeError::NotUtf8 => write!(f, "text that isn't UTF-8"),
            DecodeError::BadAnimation => write!(f, "an animation out of range"),
            DecodeError::TrailingBytes => write!(f, "bytes after EndFrame"),
            DecodeError::UnknownHandle(h) => write!(f, "unknown handle {h}"),
            DecodeError::HandleInUse(h) => write!(f, "handle {h} already exists"),
            DecodeError::WrongKind { op, handle } => write!(f, "op {op} on handle {handle}"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// One frame's stream as ops, `EndFrame` last; an empty stream is no ops.
pub fn decode(bytes: &[u8]) -> Result<Vec<Op>, DecodeError> {
    if bytes.is_empty() {
        return Ok(vec![]);
    }
    let mut r = Reader { bytes, at: 0 };
    let version = r.u8()?;
    if version != FORMAT_VERSION {
        return Err(DecodeError::Version(version));
    }
    let mut ops = vec![];
    loop {
        let op = r.op()?;
        let end = op == Op::EndFrame;
        ops.push(op);
        if end {
            break;
        }
    }
    if r.at != bytes.len() {
        return Err(DecodeError::TrailingBytes);
    }
    Ok(ops)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], DecodeError> {
        let end = self.at.checked_add(n).ok_or(DecodeError::Truncated)?;
        let out = self.bytes.get(self.at..end).ok_or(DecodeError::Truncated)?;
        self.at = end;
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, DecodeError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn f32(&mut self) -> Result<f32, DecodeError> {
        Ok(f32::from_bits(self.u32()?))
    }

    fn f32s<const N: usize>(&mut self) -> Result<[f32; N], DecodeError> {
        let mut out = [0.0; N];
        for v in &mut out {
            *v = self.f32()?;
        }
        Ok(out)
    }

    fn f64(&mut self) -> Result<f64, DecodeError> {
        let mut b = [0; 8];
        b.copy_from_slice(self.take(8)?);
        Ok(f64::from_le_bytes(b))
    }

    /// A key list of an `Animate`: n u32 × (key f32, `value`, `size` bytes with its key), the
    /// keys ascending within 0 … 1.
    fn keys<T>(
        &mut self,
        size: usize,
        mut value: impl FnMut(&mut Self) -> Result<T, DecodeError>,
    ) -> Result<Vec<(f32, T)>, DecodeError> {
        let n = self.count(size)?;
        let mut out = Vec::with_capacity(n);
        let mut last = 0.0;
        for _ in 0..n {
            let at = self.f32()?;
            // NaN is in no range.
            if !(last..=1.0).contains(&at) {
                return Err(DecodeError::BadAnimation);
            }
            last = at;
            out.push((at, value(self)?));
        }
        Ok(out)
    }

    /// A count of items at least `size` bytes each, checked against what's left.
    fn count(&mut self, size: usize) -> Result<usize, DecodeError> {
        let n = self.u32()? as usize;
        if n.saturating_mul(size) > self.bytes.len() - self.at {
            return Err(DecodeError::Truncated);
        }
        Ok(n)
    }

    /// A flag byte: 0 or 1.
    fn flag(&mut self, op: u8) -> Result<bool, DecodeError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            value => Err(DecodeError::BadValue { op, value }),
        }
    }

    fn point(&mut self) -> Result<tiny_skia::Point, DecodeError> {
        let [x, y] = self.f32s()?;
        Ok(tiny_skia::Point::from_xy(x, y))
    }

    fn path(&mut self, op: u8) -> Result<Vec<PathSegment>, DecodeError> {
        let n = self.count(1)?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(match self.u8()? {
                0 => PathSegment::MoveTo(self.point()?),
                1 => PathSegment::LineTo(self.point()?),
                2 => PathSegment::QuadTo(self.point()?, self.point()?),
                3 => PathSegment::CubicTo(self.point()?, self.point()?, self.point()?),
                4 => PathSegment::Close,
                value => return Err(DecodeError::BadValue { op, value }),
            });
        }
        Ok(out)
    }

    fn op(&mut self) -> Result<Op, DecodeError> {
        let op = self.u8()?;
        let handle = self.u32()?;
        Ok(match op {
            code::END_FRAME => Op::EndFrame,
            code::CREATE => {
                let value = self.u8()?;
                let kind =
                    LayerKind::from_byte(value).ok_or(DecodeError::BadValue { op, value })?;
                Op::Create { handle, kind }
            }
            code::REMOVE => Op::Remove { handle },
            code::CHILDREN => {
                let n = self.count(4)?;
                let children = (0..n).map(|_| self.u32()).collect::<Result<_, _>>()?;
                Op::Children { handle, children }
            }
            code::MASK => Op::Mask {
                handle,
                container: self.u32()?,
            },
            code::TRANSFORM => {
                let [sx, ky, kx, sy, tx, ty] = self.f32s()?;
                Op::Transform {
                    handle,
                    transform: Transform::from_row(sx, ky, kx, sy, tx, ty),
                }
            }
            code::OPACITY => Op::Opacity {
                handle,
                opacity: self.f32()?,
            },
            code::PATH => Op::Path {
                handle,
                path: self.path(op)?,
            },
            code::FILL => {
                let color = if self.flag(op)? {
                    Some(self.f32s()?)
                } else {
                    None
                };
                Op::Fill { handle, color }
            }
            code::STROKE => {
                let stroke = if self.flag(op)? {
                    let width = self.f32()?;
                    let color = self.f32s()?;
                    let n = self.count(4)?;
                    let dash = (0..n).map(|_| self.f32()).collect::<Result<_, _>>()?;
                    Some(OpStroke { width, color, dash })
                } else {
                    None
                };
                Op::Stroke { handle, stroke }
            }
            code::GRADIENT => {
                let [sx, sy, ex, ey] = self.f32s()?;
                let n = self.count(20)?;
                let stops = (0..n)
                    .map(|_| Ok((self.f32s()?, self.f32()?)))
                    .collect::<Result<_, DecodeError>>()?;
                Op::Gradient {
                    handle,
                    gradient: OpGradient {
                        start: [sx, sy],
                        end: [ex, ey],
                        stops,
                        frame: self.f32s()?,
                    },
                }
            }
            code::SHADOW => {
                let shadow = if self.flag(op)? {
                    let color = self.f32s()?;
                    let [opacity, radius, dx, dy] = self.f32s()?;
                    let path = if self.flag(op)? {
                        Some(self.path(op)?)
                    } else {
                        None
                    };
                    Some(OpShadow {
                        color,
                        opacity,
                        radius,
                        offset: [dx, dy],
                        path,
                    })
                } else {
                    None
                };
                Op::Shadow { handle, shadow }
            }
            code::TEXT => {
                let n = self.count(1)?;
                let text = std::str::from_utf8(self.take(n)?)
                    .map_err(|_| DecodeError::NotUtf8)?
                    .to_string();
                let font = match self.u8()? {
                    0 => FontKind::System,
                    1 => FontKind::Rounded,
                    value => return Err(DecodeError::BadValue { op, value }),
                };
                let [size, weight] = self.f32s()?;
                let color = self.f32s()?;
                let frame = self.f32s()?;
                let align = match self.u8()? {
                    0 => Align::Left,
                    1 => Align::Center,
                    2 => Align::Right,
                    value => return Err(DecodeError::BadValue { op, value }),
                };
                let upright = self.flag(op)?;
                Op::Text {
                    handle,
                    text: OpText {
                        text,
                        font,
                        size,
                        weight,
                        color,
                        frame,
                        align,
                        upright,
                    },
                }
            }
            code::ANIMATE => {
                let began = self.f64()?;
                let duration = self.f64()?;
                let ease_out = self.flag(op)?;
                if !(began.is_finite() && duration.is_finite() && duration > 0.0) {
                    return Err(DecodeError::BadAnimation);
                }
                let transform_keys = self.keys(28, |r| {
                    let [sx, ky, kx, sy, tx, ty] = r.f32s()?;
                    Ok(Transform::from_row(sx, ky, kx, sy, tx, ty))
                })?;
                let opacity_keys = self.keys(8, |r| r.f32())?;
                Op::Animate {
                    handle,
                    animation: OpAnimation {
                        began,
                        duration,
                        ease_out,
                        transform_keys,
                        opacity_keys,
                    },
                }
            }
            _ => return Err(DecodeError::UnknownOp(op)),
        })
    }
}
