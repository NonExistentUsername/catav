//! The reference executor.

use super::{
    CANVAS, DecodeError, LayerKind, Op, OpAnimation, OpGradient, OpShadow, OpStroke, OpText, rgba,
};
use crate::display_list::{DisplayList, Mask, Node, Paint};
use std::collections::{HashMap, HashSet};
use tiny_skia::{PathSegment, Transform};

/// The reference executor: a record per handle, as a backend keeps a layer per handle. What it
/// does with each op is what an executor must do:
/// - `Create` makes a layer of its kind, as a fresh layer is (identity transform, opacity 1, no
///   shadow, mask or sublayers); `Remove` drops it;
/// - `Children` replaces a group's sublayers (the canvas's too), `Mask` sets or clears its mask;
/// - `Transform`, `Opacity` and `Shadow` set a group's properties; `Path`, `Fill` and `Stroke` a
///   shape's; `Gradient` a gradient's; `Text` a text layer's;
/// - `Animate` adds the group's animation (replacing one it had), leaving its model values;
/// - anything else is refused: an unknown or reused handle, an op the layer's kind doesn't take.
pub struct OpTree {
    records: HashMap<u32, Record>,
}

/// What one layer holds. `None` content was never set.
struct Record {
    kind: LayerKind,
    children: Vec<u32>,
    mask: u32,
    transform: Transform,
    opacity: f32,
    shadow: Option<OpShadow>,
    path: Option<Vec<PathSegment>>,
    fill: Option<Option<[f32; 4]>>,
    stroke: Option<Option<OpStroke>>,
    gradient: Option<OpGradient>,
    text: Option<OpText>,
    animation: Option<OpAnimation>,
}

impl Record {
    fn new(kind: LayerKind) -> Record {
        Record {
            kind,
            children: vec![],
            mask: 0,
            transform: Transform::identity(),
            opacity: 1.0,
            shadow: None,
            path: None,
            fill: None,
            stroke: None,
            gradient: None,
            text: None,
            animation: None,
        }
    }
}

impl Default for OpTree {
    fn default() -> Self {
        OpTree::new()
    }
}

impl OpTree {
    /// An empty canvas (handle 0).
    pub fn new() -> OpTree {
        OpTree {
            records: HashMap::from([(CANVAS, Record::new(LayerKind::Group))]),
        }
    }

    /// Applies one frame's ops, stopping at the first it refuses.
    pub fn apply(&mut self, ops: &[Op]) -> Result<(), DecodeError> {
        for op in ops {
            self.apply_one(op)?;
        }
        Ok(())
    }

    fn apply_one(&mut self, op: &Op) -> Result<(), DecodeError> {
        use LayerKind::{Gradient, Group, Shape, Text};
        let handle = op.handle();
        match op {
            Op::EndFrame => {}
            Op::Create { kind, .. } => {
                if self.records.contains_key(&handle) {
                    return Err(DecodeError::HandleInUse(handle));
                }
                self.records.insert(handle, Record::new(*kind));
            }
            Op::Remove { .. } => {
                self.layer(op, None)?;
                self.records.remove(&handle);
            }
            Op::Children { children, .. } => {
                for &c in children {
                    self.attachable(op, c)?;
                }
                self.layer(op, Some(Group))?.children.clone_from(children);
            }
            Op::Mask { container, .. } => {
                if *container != 0 && self.attachable(op, *container)? != Group {
                    return Err(DecodeError::WrongKind {
                        op: op.code(),
                        handle: *container,
                    });
                }
                self.layer(op, Some(Group))?.mask = *container;
            }
            Op::Transform { transform, .. } => self.layer(op, Some(Group))?.transform = *transform,
            Op::Opacity { opacity, .. } => self.layer(op, Some(Group))?.opacity = *opacity,
            Op::Shadow { shadow, .. } => self.layer(op, Some(Group))?.shadow.clone_from(shadow),
            Op::Path { path, .. } => self.layer(op, Some(Shape))?.path = Some(path.clone()),
            Op::Fill { color, .. } => self.layer(op, Some(Shape))?.fill = Some(*color),
            Op::Stroke { stroke, .. } => self.layer(op, Some(Shape))?.stroke = Some(stroke.clone()),
            Op::Gradient { gradient, .. } => {
                self.layer(op, Some(Gradient))?.gradient = Some(gradient.clone())
            }
            Op::Text { text, .. } => self.layer(op, Some(Text))?.text = Some(text.clone()),
            Op::Animate { animation, .. } => {
                self.layer(op, Some(Group))?.animation = Some(animation.clone())
            }
        }
        Ok(())
    }

    /// The record `op` is for: one that exists, of `kind` when given. The canvas takes only
    /// `Children`.
    fn layer(&mut self, op: &Op, kind: Option<LayerKind>) -> Result<&mut Record, DecodeError> {
        let handle = op.handle();
        let wrong = DecodeError::WrongKind {
            op: op.code(),
            handle,
        };
        if handle == CANVAS && !matches!(op, Op::Children { .. }) {
            return Err(wrong);
        }
        let r = self
            .records
            .get_mut(&handle)
            .ok_or(DecodeError::UnknownHandle(handle))?;
        if kind.is_some_and(|k| k != r.kind) {
            return Err(wrong);
        }
        Ok(r)
    }

    /// The kind of `h`, a layer `op` attaches as a sublayer or mask: one that exists and isn't
    /// the canvas.
    fn attachable(&self, op: &Op, h: u32) -> Result<LayerKind, DecodeError> {
        if h == CANVAS {
            return Err(DecodeError::WrongKind {
                op: op.code(),
                handle: h,
            });
        }
        self.records
            .get(&h)
            .map(|r| r.kind)
            .ok_or(DecodeError::UnknownHandle(h))
    }

    /// Whether the tree under the canvas is exactly `list`: every layer's kind, properties,
    /// sublayers and mask, and no layer held outside it. The error names the first difference
    /// by its path of node ids (never a text layer's string).
    pub fn matches(&self, list: &DisplayList) -> Result<(), String> {
        let canvas = &self.records[&CANVAS];
        let [root] = canvas.children[..] else {
            return Err(format!(
                "the canvas holds {} layers, not 1",
                canvas.children.len()
            ));
        };
        let mut seen = HashSet::new();
        self.check(root, &list.root, "", &mut seen)?;
        if let Some(stray) = self
            .records
            .keys()
            .filter(|&&h| h != CANVAS && !seen.contains(&h))
            .min()
        {
            return Err(format!("handle {stray} is held but not in the tree"));
        }
        Ok(())
    }

    fn check(
        &self,
        h: u32,
        node: &Node,
        parent: &str,
        seen: &mut HashSet<u32>,
    ) -> Result<(), String> {
        let id = node.id();
        let here = format!("{parent}/{}#{}", id.0, id.1);
        let r = self.record(h, &here, seen)?;
        let kind = LayerKind::of(node);
        if r.kind != kind {
            return Err(format!("{here}: a {:?} layer, not {kind:?}", r.kind));
        }
        let differs = |what: &str| Err(format!("{here}: the {what} differs"));
        match node {
            Node::Group {
                transform,
                opacity,
                mask,
                shadow,
                children,
                animation,
                ..
            } => {
                if r.transform != *transform {
                    return differs("transform");
                }
                if r.opacity != *opacity {
                    return differs("opacity");
                }
                if r.shadow != shadow.as_ref().map(OpShadow::of) {
                    return differs("shadow");
                }
                if r.animation != animation.as_ref().map(OpAnimation::of) {
                    return differs("animation");
                }
                match mask {
                    None if r.mask != 0 => return differs("mask"),
                    None => {}
                    Some(Mask::Shapes(nodes)) => {
                        let there = format!("{here}/mask");
                        let c = self.record(r.mask, &there, seen)?;
                        let plain = Record::new(LayerKind::Group);
                        if c.kind != LayerKind::Group
                            || c.transform != plain.transform
                            || c.opacity != plain.opacity
                            || c.shadow.is_some()
                            || c.animation.is_some()
                            || c.mask != 0
                        {
                            return Err(format!("{there}: not a plain container"));
                        }
                        self.check_list(&c.children, nodes, &there, seen)?;
                    }
                }
                self.check_list(&r.children, children, &here, seen)
            }
            Node::Shape {
                fill: Some(paint @ Paint::Linear { .. }),
                ..
            } => {
                if r.gradient != OpGradient::of(paint) {
                    return differs("gradient");
                }
                Ok(())
            }
            Node::Shape {
                path, fill, stroke, ..
            } => {
                if !r
                    .path
                    .as_ref()
                    .is_some_and(|p| p.iter().copied().eq(path.segments()))
                {
                    return differs("path");
                }
                let fill = match fill {
                    Some(Paint::Solid(c)) => Some(rgba(*c)),
                    _ => None,
                };
                if r.fill != Some(fill) {
                    return differs("fill");
                }
                if r.stroke != Some(stroke.as_ref().map(OpStroke::of)) {
                    return differs("stroke");
                }
                Ok(())
            }
            Node::Text(run) => {
                if r.text != Some(OpText::of(run)) {
                    return differs("text");
                }
                Ok(())
            }
        }
    }

    fn check_list(
        &self,
        handles: &[u32],
        nodes: &[Node],
        here: &str,
        seen: &mut HashSet<u32>,
    ) -> Result<(), String> {
        if handles.len() != nodes.len() {
            return Err(format!(
                "{here}: {} sublayers, not {}",
                handles.len(),
                nodes.len()
            ));
        }
        for (&h, n) in handles.iter().zip(nodes) {
            self.check(h, n, here, seen)?;
        }
        Ok(())
    }

    /// `h`'s record, seen for the first time.
    fn record(&self, h: u32, here: &str, seen: &mut HashSet<u32>) -> Result<&Record, String> {
        let r = self
            .records
            .get(&h)
            .ok_or_else(|| format!("{here}: handle {h} doesn't exist"))?;
        if !seen.insert(h) {
            return Err(format!("{here}: handle {h} is in the tree twice"));
        }
        Ok(r)
    }
}
