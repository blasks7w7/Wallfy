//! Docking is a tree of splits. A pane occurs exactly once; removing one collapses its split.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Axis {
    Horizontal,
    Vertical,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
    Center,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Dock {
    Pane(String),
    Split {
        axis: Axis,
        ratio: f32,
        first: Box<Dock>,
        second: Box<Dock>,
    },
}
impl Default for Dock {
    fn default() -> Self {
        Self::Split {
            axis: Axis::Horizontal,
            ratio: 0.09,
            first: Box::new(Self::Pane("navigation".into())),
            second: Box::new(Self::Split {
                axis: Axis::Horizontal,
                ratio: 0.71,
                first: Box::new(Self::Pane("library".into())),
                second: Box::new(Self::Pane("player".into())),
            }),
        }
    }
}
impl Dock {
    pub fn panes(&self) -> Vec<String> {
        match self {
            Self::Pane(id) => vec![id.clone()],
            Self::Split { first, second, .. } => [first.panes(), second.panes()].concat(),
        }
    }
    pub fn remove(self, id: &str) -> Option<Self> {
        match self {
            Self::Pane(ref name) if name == id => None,
            Self::Pane(_) => Some(self),
            Self::Split {
                axis,
                ratio,
                first,
                second,
            } => match (first.remove(id), second.remove(id)) {
                (Some(a), Some(b)) => Some(Self::Split {
                    axis,
                    ratio,
                    first: Box::new(a),
                    second: Box::new(b),
                }),
                (a, b) => a.or(b),
            },
        }
    }
    pub fn insert_at(&mut self, target: &str, source: &str, edge: Edge) -> bool {
        match self {
            Self::Pane(id) if id == target => {
                let old = Box::new(Self::Pane(id.clone()));
                let new = Box::new(Self::Pane(source.into()));
                let before = matches!(edge, Edge::Left | Edge::Top);
                let axis = if matches!(edge, Edge::Top | Edge::Bottom) {
                    Axis::Vertical
                } else {
                    Axis::Horizontal
                };
                let (first, second) = if before { (new, old) } else { (old, new) };
                *self = Self::Split {
                    axis,
                    ratio: 0.5,
                    first,
                    second,
                };
                true
            }
            Self::Split { first, second, .. } => {
                first.insert_at(target, source, edge) || second.insert_at(target, source, edge)
            }
            _ => false,
        }
    }
    pub fn move_pane(&mut self, source: &str, target: &str, edge: Edge) -> bool {
        if source == target || !self.panes().iter().any(|id| id == target) {
            return false;
        }
        if edge == Edge::Center {
            fn swap(tree: &mut Dock, a: &str, b: &str) {
                match tree {
                    Dock::Pane(id) => {
                        if id == a {
                            *id = b.into();
                        } else if id == b {
                            *id = a.into();
                        }
                    }
                    Dock::Split { first, second, .. } => {
                        swap(first, a, b);
                        swap(second, a, b);
                    }
                }
            }
            if self.panes().iter().any(|id| id == source) {
                swap(self, source, target);
                return true;
            }
        }
        if let Some(mut tree) = self.clone().remove(source) {
            if tree.insert_at(target, source, edge) {
                *self = tree;
                return true;
            }
        }
        false
    }
    pub fn valid(&self) -> bool {
        let panes = self.panes();
        let allowed = ["navigation", "library", "player", "queue", "decorations"];
        panes.iter().all(|p| allowed.contains(&p.as_str()))
            && panes.len()
                == panes
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
    }
}

/// Reordering uses insertion, so adjacent items make room without overlap.
pub fn move_item(order: &mut Vec<String>, source: &str, target: &str) {
    if source == target {
        return;
    }
    if let Some(from) = order.iter().position(|id| id == source) {
        let to = order
            .iter()
            .position(|id| id == target)
            .unwrap_or(order.len() - 1);
        let item = order.remove(from);
        order.insert(to, item);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn docking_never_loses_or_duplicates_a_section() {
        let mut tree = Dock::default();
        assert!(tree.move_pane("player", "library", Edge::Bottom));
        assert!(tree.valid());
        assert_eq!(tree.panes().len(), 3);
        assert!(tree.move_pane("navigation", "player", Edge::Center));
        assert!(tree.valid());
        assert!(!tree.move_pane("library", "library", Edge::Left));
        assert!(tree.insert_at("player", "queue", Edge::Right));
        assert!(tree.valid());
        let without = tree.remove("queue").unwrap();
        assert!(without.valid());
        assert_eq!(without.panes().len(), 3);
    }
    #[test]
    fn ordered_moves_insert_without_losing_items() {
        let mut order = vec!["a".into(), "b".into(), "c".into()];
        move_item(&mut order, "c", "a");
        assert_eq!(order, vec!["c", "a", "b"]);
    }
}
