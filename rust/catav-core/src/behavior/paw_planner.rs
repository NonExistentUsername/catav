//! `Behavior/PawPlanner.swift`.

use crate::animation::animation_layer::PawPair;
use crate::geom::Point;
use crate::keyboard::key_code::{KeyCode, KeyRole, ModifierKind, Side};
use crate::keyboard::keyboard_geometry::KeyboardGeometry;

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Paw {
    Left,
    Right,
}

impl Paw {
    /// Swift's `CaseIterable.allCases`.
    pub const ALL: [Paw; 2] = [Paw::Left, Paw::Right];

    pub fn other(self) -> Paw {
        if self == Paw::Left {
            Paw::Right
        } else {
            Paw::Left
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PawAssignment {
    pub paw: Paw,
    /// Where the paw lands, in keyboard units: key center x, a little below the key's top edge.
    pub target: Point,
    /// Modifiers stay pressed until released.
    pub hold: bool,
    pub is_return: bool,
    /// The canonical key the paw presses (aliases resolved), for lighting the right keycap.
    pub code: KeyCode,
}

/// Decides which paw presses which key. Never queues: every key gets an answer immediately.
#[derive(Clone, Debug)]
pub struct PawPlanner {
    geometry: KeyboardGeometry,
    held: PawPair<Option<KeyCode>>,
    last_non_space_paw: Paw,
}

impl PawPlanner {
    pub fn new(geometry: KeyboardGeometry) -> PawPlanner {
        PawPlanner {
            geometry,
            held: PawPair::default(),
            last_non_space_paw: Paw::Left,
        }
    }

    pub fn geometry(&self) -> &KeyboardGeometry {
        &self.geometry
    }

    /// The modifier each paw holds (Swift's `[Paw: KeyCode]`).
    pub fn held(&self) -> PawPair<Option<KeyCode>> {
        self.held
    }

    pub fn key_down(&mut self, code: KeyCode) -> Option<PawAssignment> {
        if let Some(cap) = self.geometry.cap(code) {
            let target = Point::new(cap.rect.mid_x(), cap.rect.min_y() - 0.07);
            return Some(match cap.role {
                KeyRole::Modifier(kind, side) => {
                    let own = if side == Side::Left {
                        Paw::Left
                    } else {
                        Paw::Right
                    };
                    let mut paw = own;
                    if let Some(h) = self.held[own]
                        && h != cap.code
                        && self.held[own.other()].is_none()
                    {
                        paw = own.other();
                    }
                    let hold = kind != ModifierKind::CapsLock;
                    if hold {
                        self.held[paw] = Some(cap.code);
                    }
                    PawAssignment {
                        paw,
                        target,
                        hold,
                        is_return: false,
                        code: cap.code,
                    }
                }
                KeyRole::Space => {
                    let paw = self.free(self.last_non_space_paw.other());
                    PawAssignment {
                        paw,
                        target,
                        hold: false,
                        is_return: false,
                        code: cap.code,
                    }
                }
                KeyRole::Character | KeyRole::Special => {
                    let paw = self.free(if target.x < self.geometry.size.width / 2.0 {
                        Paw::Left
                    } else {
                        Paw::Right
                    });
                    self.last_non_space_paw = paw;
                    PawAssignment {
                        paw,
                        target,
                        hold: false,
                        is_return: cap.code == KeyCode::RETURN,
                        code: cap.code,
                    }
                }
            });
        }
        if let Some(slot) = self.geometry.strip_target(code) {
            let target = Point::new(slot.mid_x(), slot.mid_y());
            let paw = self.free(if target.x < self.geometry.size.width / 2.0 {
                Paw::Left
            } else {
                Paw::Right
            });
            self.last_non_space_paw = paw;
            return Some(PawAssignment {
                paw,
                target,
                hold: false,
                is_return: false,
                code,
            });
        }
        None
    }

    /// Releases a held modifier. Returns the paw that let go, if any.
    pub fn key_up(&mut self, code: KeyCode) -> Option<Paw> {
        let canonical = self.geometry.cap(code).map(|c| c.code).unwrap_or(code);
        let paw = Paw::ALL
            .into_iter()
            .find(|&p| self.held[p] == Some(canonical))?;
        self.held[paw] = None;
        Some(paw)
    }

    pub fn release_all(&mut self) {
        self.held = PawPair::default();
    }

    fn free(&self, paw: Paw) -> Paw {
        if self.held[paw].is_some() && self.held[paw.other()].is_none() {
            return paw.other();
        }
        paw
    }
}
