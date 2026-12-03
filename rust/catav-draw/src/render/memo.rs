//! Parts of the display list kept between frames. A frame changes a few dozen of the list's
//! nodes; the rest comes back as it was. A [`Memo`] hands back the part it built last while the
//! inputs it was built from stay the same, and a [`SharedList`] hands back the list it holds
//! while a new one is equal to it, so an unchanged part is the very [`Shared`] one of the last
//! frame: the layer differ skips it by pointer, and nothing in it is built, cloned or freed.
//!
//! What a frame shows doesn't depend on them: a memo's part equals the one its inputs would
//! build now (debug builds build it again and check), and a shared list equals the new one.

use crate::display_list::{Node, Nodes, Shared};
use std::cell::RefCell;
use std::fmt;

/// The last value built, and the inputs it was built from.
pub struct Memo<K, V>(RefCell<Option<(K, V)>>);

impl<K: PartialEq, V: Clone + PartialEq> Memo<K, V> {
    pub fn new() -> Memo<K, V> {
        Memo(RefCell::new(None))
    }

    /// The value `build` makes from `key`: the one kept, if it was built from an equal key, or
    /// a new one, then kept. `build` must depend on nothing but what `key` holds (and what the
    /// memo's owner clears it on).
    pub fn get(&self, key: K, build: impl FnOnce() -> V) -> V {
        let kept = match &*self.0.borrow() {
            Some((k, v)) if *k == key => Some(v.clone()),
            _ => None,
        };
        if let Some(v) = kept {
            #[cfg(debug_assertions)]
            assert!(
                build() == v,
                "a memo kept a part its inputs no longer build"
            );
            return v;
        }
        let v = build();
        *self.0.borrow_mut() = Some((key, v.clone()));
        v
    }

    /// Forgets the value: what it was built from changed outside its key.
    pub fn clear(&mut self) {
        *self.0.get_mut() = None;
    }
}

impl<K: PartialEq, V: Clone + PartialEq> Default for Memo<K, V> {
    fn default() -> Self {
        Memo::new()
    }
}

impl<K: Clone, V: Clone> Clone for Memo<K, V> {
    fn clone(&self) -> Self {
        Memo(RefCell::new(self.0.borrow().clone()))
    }
}

impl<K, V> fmt::Debug for Memo<K, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Memo")
    }
}

/// The list last built at one place in the tree.
#[derive(Clone, Default)]
pub struct SharedList(RefCell<Option<Nodes>>);

impl SharedList {
    /// `nodes` as a shared list: the one kept, when it is equal (cheap when its nodes are the
    /// kept ones), or `nodes`, then kept.
    pub fn share(&self, nodes: Vec<Node>) -> Nodes {
        if let Some(kept) = &*self.0.borrow()
            && **kept == nodes
        {
            return kept.clone();
        }
        let list = Shared::new(nodes);
        *self.0.borrow_mut() = Some(list.clone());
        list
    }
}

impl fmt::Debug for SharedList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SharedList")
    }
}
