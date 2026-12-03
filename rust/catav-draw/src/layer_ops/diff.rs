//! The differ: each frame's display list against the last one, written as ops.

use super::wire::Writer;
use super::{CANVAS, FORMAT_VERSION, LayerKind, code};
use crate::display_list::{Animation, DisplayList, Mask, Node, NodeId, Paint};
use std::collections::HashMap;

/// What the executor holds for one node: its handle, its children's layers in order, and its
/// mask's container (a group whose children are the mask's nodes).
struct Layer {
    handle: u32,
    children: Vec<Layer>,
    mask: Option<Box<Layer>>,
}

/// Diffs each frame's display list against the last one into the ops that bring the executor's
/// layer tree from one to the other.
///
/// A new layer starts as a fresh `CALayer`: identity transform, opacity 1, no shadow, mask,
/// sublayers or animation. A group gets the properties that differ from those, and its
/// `Animate` when it has an animation; a shape always gets its `Path`, `Fill` and `Stroke`, a
/// gradient its `Gradient` and a text layer its `Text`. An animation is sent only with its
/// layer's `Create`: a group whose animation changes is made again.
pub struct LayerDiff {
    /// The last list's root, as the executor holds it (none before the first frame and after a
    /// reset), and its layers. Kept as the canvas's child list, so the root is keyed like any
    /// child.
    previous: Vec<Node>,
    layers: Vec<Layer>,
    /// The last handle issued.
    last_handle: u32,
}

impl Default for LayerDiff {
    fn default() -> Self {
        LayerDiff::new()
    }
}

impl LayerDiff {
    pub fn new() -> LayerDiff {
        LayerDiff {
            previous: vec![],
            layers: vec![],
            last_handle: 0,
        }
    }

    /// The ops that turn the last frame's tree into `list`'s, into `out` (cleared first). Empty
    /// when nothing changed.
    pub fn ops(&mut self, list: &DisplayList, out: &mut Vec<u8>) {
        out.clear();
        out.push(FORMAT_VERSION);
        let mut pass = Pass {
            last_handle: &mut self.last_handle,
            out: Writer(out),
        };
        pass.sync_list(
            CANVAS,
            &mut self.previous,
            &mut self.layers,
            std::slice::from_ref(&list.root),
        );
        if out.len() == 1 {
            out.clear();
        } else {
            Writer(out).op(code::END_FRAME, CANVAS);
        }
    }

    /// Forgets every layer: the next ops create the whole tree again, under new handles, for an
    /// executor that starts empty (a new canvas, or one whose layers were dropped).
    pub fn reset(&mut self) {
        self.previous.clear();
        self.layers.clear();
    }
}

/// One frame's diff: the handle counter and the stream being written.
struct Pass<'a> {
    last_handle: &'a mut u32,
    out: Writer<'a>,
}

impl Pass<'_> {
    fn issue(&mut self) -> u32 {
        // At the cat's churn (about one layer a frame) u32 lasts years.
        *self.last_handle += 1;
        *self.last_handle
    }

    /// Brings `old` (and `layers`, its layers), the children of `parent`, to `new`, and sends
    /// `Children` when the handles changed.
    fn sync_list(
        &mut self,
        parent: u32,
        old: &mut Vec<Node>,
        layers: &mut Vec<Layer>,
        new: &[Node],
    ) {
        let same_keys =
            old.len() == new.len() && old.iter().zip(new).all(|(o, n)| o.id() == n.id());
        let mut changed = false;
        if same_keys {
            for ((o, layer), n) in old.iter_mut().zip(layers.iter_mut()).zip(new) {
                changed |= self.sync(o, layer, n);
            }
        } else {
            changed = true;
            let mut by_key: HashMap<(NodeId, u32), (usize, Node, Layer)> = keys(old)
                .into_iter()
                .zip(old.drain(..).zip(layers.drain(..)).enumerate())
                .map(|(key, (i, (o, layer)))| (key, (i, o, layer)))
                .collect();
            for (key, n) in keys(new).into_iter().zip(new) {
                match by_key.remove(&key) {
                    Some((_, mut o, mut layer)) => {
                        self.sync(&mut o, &mut layer, n);
                        old.push(o);
                        layers.push(layer);
                    }
                    None => {
                        layers.push(self.create(n));
                        old.push(n.clone());
                    }
                }
            }
            // Removed in their old order, so the stream doesn't depend on the map's.
            let mut gone: Vec<(usize, Node, Layer)> = by_key.into_values().collect();
            gone.sort_by_key(|g| g.0);
            for (_, _, layer) in &gone {
                self.remove(layer);
            }
        }
        if changed {
            self.out.children(parent, layers.iter().map(|l| l.handle));
        }
    }

    /// Brings `old` and its `layer` to `new` (same key). True when the layer was re-created
    /// under a new handle: a kind or an animation changed.
    fn sync(&mut self, old: &mut Node, layer: &mut Layer, new: &Node) -> bool {
        if *old == *new {
            return false;
        }
        if LayerKind::of(old) != LayerKind::of(new) || animation(old) != animation(new) {
            self.remove(layer);
            *layer = self.create(new);
            *old = new.clone();
            return true;
        }
        let h = layer.handle;
        match (old, new) {
            (
                Node::Group {
                    transform: old_transform,
                    opacity: old_opacity,
                    shadow: old_shadow,
                    mask: old_mask,
                    children: old_children,
                    is_static: old_static,
                    ..
                },
                Node::Group {
                    transform,
                    opacity,
                    shadow,
                    mask,
                    children,
                    is_static,
                    ..
                },
            ) => {
                if old_transform != transform {
                    self.out.transform(h, transform);
                    *old_transform = *transform;
                }
                if old_opacity != opacity {
                    self.out.opacity(h, *opacity);
                    *old_opacity = *opacity;
                }
                if old_shadow != shadow {
                    self.out.shadow(h, shadow.as_ref());
                    old_shadow.clone_from(shadow);
                }
                *old_static = *is_static;
                self.sync_list(h, old_children, &mut layer.children, children);
                self.sync_mask(h, old_mask, &mut layer.mask, mask);
            }
            (old, new) => {
                self.leaf(h, Some(&*old), new);
                *old = new.clone();
            }
        }
        false
    }

    fn sync_mask(
        &mut self,
        h: u32,
        old: &mut Option<Mask>,
        layer: &mut Option<Box<Layer>>,
        new: &Option<Mask>,
    ) {
        match (old.as_mut(), layer.as_mut(), new) {
            (Some(Mask::Shapes(old_nodes)), Some(container), Some(Mask::Shapes(nodes))) => {
                let c = container.handle;
                self.sync_list(c, old_nodes, &mut container.children, nodes);
            }
            (_, Some(container), None) => {
                self.out.mask(h, 0);
                self.remove(container);
                *layer = None;
                *old = None;
            }
            (_, None, Some(Mask::Shapes(nodes))) => {
                *layer = Some(Box::new(self.create_mask(h, nodes)));
                old.clone_from(new);
            }
            _ => {}
        }
    }

    fn create(&mut self, node: &Node) -> Layer {
        let h = self.issue();
        self.out.create(h, LayerKind::of(node));
        let mut layer = Layer {
            handle: h,
            children: vec![],
            mask: None,
        };
        match node {
            Node::Group {
                transform,
                opacity,
                shadow,
                mask,
                children,
                animation,
                ..
            } => {
                if !transform.is_identity() {
                    self.out.transform(h, transform);
                }
                if *opacity != 1.0 {
                    self.out.opacity(h, *opacity);
                }
                if let Some(s) = shadow {
                    self.out.shadow(h, Some(s));
                }
                if let Some(a) = animation {
                    self.out.animate(h, a);
                }
                layer.children = children.iter().map(|c| self.create(c)).collect();
                if !layer.children.is_empty() {
                    self.out
                        .children(h, layer.children.iter().map(|l| l.handle));
                }
                if let Some(Mask::Shapes(nodes)) = mask {
                    layer.mask = Some(Box::new(self.create_mask(h, nodes)));
                }
            }
            leaf => self.leaf(h, None, leaf),
        }
        layer
    }

    /// A container group holding `nodes`, set as `h`'s mask.
    fn create_mask(&mut self, h: u32, nodes: &[Node]) -> Layer {
        let c = self.issue();
        self.out.create(c, LayerKind::Group);
        let children: Vec<Layer> = nodes.iter().map(|n| self.create(n)).collect();
        if !children.is_empty() {
            self.out.children(c, children.iter().map(|l| l.handle));
        }
        self.out.mask(h, c);
        Layer {
            handle: c,
            children,
            mask: None,
        }
    }

    /// Removes the layer, its sublayers and its mask: every handle in it goes.
    fn remove(&mut self, layer: &Layer) {
        for c in &layer.children {
            self.remove(c);
        }
        if let Some(m) = &layer.mask {
            self.remove(m);
        }
        self.out.op(code::REMOVE, layer.handle);
    }

    /// A shape's, gradient's or text's content: what differs from `old`, or all of it. A
    /// gradient layer gets only its `Gradient`: the renderers give a gradient its frame's rect
    /// as its path and no stroke, which a `CAGradientLayer` fills by itself.
    fn leaf(&mut self, h: u32, old: Option<&Node>, new: &Node) {
        match new {
            Node::Shape {
                fill: Some(paint @ Paint::Linear { .. }),
                ..
            } => {
                let old_fill = match old {
                    Some(Node::Shape { fill, .. }) => fill.as_ref(),
                    _ => None,
                };
                if old_fill != Some(paint) {
                    self.out.gradient(h, paint);
                }
            }
            Node::Shape {
                path, fill, stroke, ..
            } => {
                let (old_path, old_fill, old_stroke) = match old {
                    Some(Node::Shape {
                        path, fill, stroke, ..
                    }) => (Some(path), Some(fill), Some(stroke)),
                    _ => (None, None, None),
                };
                if old_path != Some(path) {
                    self.out.path_op(h, path);
                }
                if old_fill != Some(fill) {
                    self.out.fill(h, fill.as_ref());
                }
                if old_stroke != Some(stroke) {
                    self.out.stroke(h, stroke.as_ref());
                }
            }
            Node::Text(run) => {
                if !matches!(old, Some(Node::Text(o)) if o == run) {
                    self.out.text(h, run);
                }
            }
            // A group's properties are `sync`'s and `create`'s.
            Node::Group { .. } => {}
        }
    }
}

/// A group's animation; none for a leaf.
fn animation(node: &Node) -> Option<&Animation> {
    match node {
        Node::Group { animation, .. } => animation.as_ref(),
        _ => None,
    }
}

/// Each node's key within its list: its id and how many earlier siblings have that id.
fn keys(list: &[Node]) -> Vec<(NodeId, u32)> {
    let mut seen: HashMap<NodeId, u32> = HashMap::new();
    list.iter()
        .map(|n| {
            let id = n.id();
            let occurrence = seen.entry(id).or_insert(0);
            *occurrence += 1;
            (id, *occurrence - 1)
        })
        .collect()
}
