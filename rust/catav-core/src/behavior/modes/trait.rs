//! `Behavior/Modes/Trait.swift`.

use super::strategies::bare_type_name;
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;

/// One setting of a mode (its gaze, its breathing, its frame rate, …). A mode lists the traits it
/// changes; every other trait is inherited from the nearest ancestor that sets it, else `standard`.
/// A new layer adds a type implementing `Trait` and reads it from the resolved mode.
///
/// A trait is replaced as a whole: a child that sets `Breathing { scale: 1.5, .. }` gets that
/// trait's other fields from where it built them, not from the parent.
pub trait Trait: Clone + Send + Sync + 'static {
    /// The value when no mode in the chain sets this trait.
    fn standard() -> Self;
}

/// One trait of any type (Swift's `any Trait`), as a mode lists it.
#[derive(Clone)]
pub struct AnyTrait {
    id: TypeId,
    name: &'static str,
    value: Arc<dyn Any + Send + Sync>,
}

impl AnyTrait {
    pub fn new<T: Trait>(value: T) -> AnyTrait {
        AnyTrait {
            id: TypeId::of::<T>(),
            name: bare_type_name::<T>(),
            value: Arc::new(value),
        }
    }

    /// The trait's type name (`String(describing: type(of: t))`).
    pub fn name(&self) -> &'static str {
        self.name
    }

    pub(crate) fn trait_type_id(&self) -> TypeId {
        self.id
    }

    /// The trait, if it is a `T` (Swift's `as? T`).
    pub fn get<T: Trait>(&self) -> Option<&T> {
        self.value.downcast_ref::<T>()
    }
}

impl<T: Trait> From<T> for AnyTrait {
    fn from(value: T) -> AnyTrait {
        AnyTrait::new(value)
    }
}

/// A set of traits, at most one per type.
#[derive(Clone, Default)]
pub struct Traits {
    stored: HashMap<TypeId, Arc<dyn Any + Send + Sync>>,
}

impl Traits {
    /// Later entries of the same type replace earlier ones.
    pub fn new(traits: &[AnyTrait]) -> Traits {
        let mut stored: HashMap<TypeId, Arc<dyn Any + Send + Sync>> = HashMap::new();
        for t in traits {
            stored.insert(t.id, t.value.clone());
        }
        Traits { stored }
    }

    /// The stored value, else `T::standard()`.
    pub fn get<T: Trait>(&self) -> T {
        self.stored
            .get(&TypeId::of::<T>())
            .and_then(|v| v.downcast_ref::<T>())
            .cloned()
            .unwrap_or_else(T::standard)
    }

    /// These traits overridden, per type, by `child`'s.
    pub(crate) fn merging(&self, child: &Traits) -> Traits {
        let mut out = self.clone();
        for (k, v) in &child.stored {
            out.stored.insert(*k, v.clone());
        }
        out
    }
}
