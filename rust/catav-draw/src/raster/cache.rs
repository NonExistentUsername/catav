//! What the rasterizer keeps between frames. For now, the offscreen layers group opacity and
//! masks draw into, reused instead of reallocated. Task 10 adds a bitmap per static subtree
//! (`Node::Group { is_static: true, .. }`), keyed by its `NodeId`, device transform and theme.

use tiny_skia::{Color, Pixmap};

/// Spare layers kept at most; deeper nesting allocates.
const SPARE: usize = 8;

#[derive(Default)]
pub struct Cache {
    spare: Vec<Pixmap>,
}

impl Cache {
    pub fn new() -> Cache {
        Cache::default()
    }

    /// A transparent layer of this size. `None` for a zero size.
    pub(crate) fn take(&mut self, width: u32, height: u32) -> Option<Pixmap> {
        match self
            .spare
            .iter()
            .position(|p| p.width() == width && p.height() == height)
        {
            Some(i) => {
                let mut p = self.spare.swap_remove(i);
                p.fill(Color::TRANSPARENT);
                Some(p)
            }
            None => Pixmap::new(width, height),
        }
    }

    pub(crate) fn give(&mut self, layer: Pixmap) {
        if self.spare.len() < SPARE {
            self.spare.push(layer);
        }
    }
}
