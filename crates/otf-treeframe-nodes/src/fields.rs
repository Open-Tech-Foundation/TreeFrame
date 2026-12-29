//! The fields a caller fills in, by name.

use crate::{ShapeKind, Tag};

/// The names of the fields a caller fills in: what
/// [`Tree::from_json_with`](crate::Tree::from_json_with) reads as a
/// [`Text::Field`](crate::Text::Field), and
/// [`json_schema`](crate::json_schema) allows.
///
/// A name that is a node's `type` already (a tag, `#text`, `img`, `svg` or an
/// SVG shape) stays that type. None by default: every other `type` is an
/// error.
///
/// ```
/// use otf_treeframe_nodes::{Fields, Limits, Node, Tree};
///
/// let json = br#"{ "type": "p", "children": [{ "type": "Clock" }] }"#;
/// assert!(Tree::from_json(json).is_err());
/// let tree = Tree::from_json_with(json, &Limits::default(), &Fields::new(["Clock"]))?;
/// let Node::Element(p) = tree.root() else { panic!() };
/// assert_eq!(p.children, [Node::field("Clock")]);
/// # Ok::<(), otf_treeframe_nodes::Error>(())
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fields {
    names: Vec<String>,
}

impl Fields {
    /// These names.
    pub fn new<S: Into<String>>(names: impl IntoIterator<Item = S>) -> Self {
        Self {
            names: names.into_iter().map(Into::into).collect(),
        }
    }

    /// Whether `name` is one of them.
    pub fn has(&self, name: &str) -> bool {
        self.names.iter().any(|n| n == name)
    }

    /// The names a field can have, each once, as given.
    pub(crate) fn usable(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for name in &self.names {
            if !is_node_type(name) && !name.is_empty() && !out.contains(&name.as_str()) {
                out.push(name);
            }
        }
        out
    }
}

/// Whether `name` is the `type` of a node that is no field.
pub(crate) fn is_node_type(name: &str) -> bool {
    matches!(name, "#text" | "img" | "svg")
        || Tag::from_name(name).is_some()
        || ShapeKind::is_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usable_names_are_no_node_types() {
        let fields = Fields::new(["Page", "div", "", "#text", "img", "path", "g", "Page", "x"]);
        assert_eq!(fields.usable(), ["Page", "x"]);
        assert!(fields.has("div") && !fields.has("page"));
        assert_eq!(Fields::default().usable(), [""; 0]);
    }
}
