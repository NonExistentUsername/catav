//! What the rasterizer keeps between frames. For now, the offscreen layers group opacity, masks
//! and shadows draw into, reused instead of reallocated. Task 10 adds a bitmap per static subtree
//! (`Node::Group { is_static: true, .. }`), keyed by its `NodeId`, device transform and theme.

use super::stroke::FineScratch;
use tiny_skia::{Color, Pixmap};

/// Spare layers kept at most; deeper nesting allocates.
const SPARE: usize = 8;

#[derive(Default)]
pub struct Cache {
    spare: Vec<Pixmap>,
    /// Thin strokes' working buffers.
    pub(super) fine: FineScratch,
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

    /// A layer of this size whose pixels are left as they were: the caller clears what it reads.
    /// `None` for a zero size.
    pub(crate) fn take_dirty(&mut self, width: u32, height: u32) -> Option<Pixmap> {
        match self
            .spare
            .iter()
            .position(|p| p.width() == width && p.height() == height)
        {
            Some(i) => Some(self.spare.swap_remove(i)),
            None => Pixmap::new(width, height),
        }
    }

    /// The sizes of the layers kept for reuse (tests: how big the rasterizer's layers were).
    pub fn spare_sizes(&self) -> Vec<(u32, u32)> {
        self.spare.iter().map(|p| (p.width(), p.height())).collect()
    }

    /// Keeps `layer` for reuse. When the spares are full it replaces the smallest one if it is
    /// larger, so the target-size layers (costly to allocate) stay while shadows' small ones,
    /// whose sizes change from frame to frame, come and go.
    pub(crate) fn give(&mut self, layer: Pixmap) {
        if self.spare.len() < SPARE {
            self.spare.push(layer);
            return;
        }
        let area = |p: &Pixmap| p.width() as u64 * p.height() as u64;
        if let Some((i, smallest)) = self
            .spare
            .iter()
            .enumerate()
            .min_by_key(|(_, p)| area(p))
            .map(|(i, p)| (i, area(p)))
            && area(&layer) > smallest
        {
            self.spare[i] = layer;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_spares_keep_the_largest_layers() {
        let mut cache = Cache::new();
        for i in 0..SPARE as u32 {
            cache.give(Pixmap::new(10 + i, 10).unwrap());
        }
        cache.give(Pixmap::new(480, 412).unwrap());
        cache.give(Pixmap::new(5, 5).unwrap());
        let sizes = cache.spare_sizes();
        assert_eq!(sizes.len(), SPARE);
        assert!(sizes.contains(&(480, 412)));
        assert!(!sizes.contains(&(10, 10)), "the smallest went");
        assert!(!sizes.contains(&(5, 5)), "a smaller one isn't kept");
        // Taken back by exact size, cleared.
        let p = cache.take(480, 412).unwrap();
        assert!(p.data().iter().all(|&b| b == 0));
        assert!(!cache.spare_sizes().contains(&(480, 412)));
    }
}
