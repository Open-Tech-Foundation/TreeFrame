//! [`LiveTree`]: a tree that is kept and changed, whose nodes keep their
//! identity.

use std::collections::HashMap;

use crate::error::Error;
use crate::limits::Limits;
use crate::node::{Node, StyleValue, Text};
use crate::path::{NodePath, Segment};
use crate::{Tree, convert, validate};

/// A node of a [`LiveTree`], text included. It stays the same through every
/// change, moves too, for as long as the node is in the tree, and is never
/// given to another node of it. It means nothing in another tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(u64);

/// One change to a [`LiveTree`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Change {
    /// Sets what a text node reads.
    Text {
        /// The text node.
        node: NodeId,
        /// Its new text.
        text: String,
    },
    /// Sets an attribute, or takes it away.
    Attribute {
        /// An element, `img` or `svg`.
        node: NodeId,
        /// Its name as in JSON: `className`, `id`, `href`, `aria-label`, ….
        name: String,
        /// Its value as text (`"2"`, `"true"`); `None` takes it away.
        value: Option<String>,
    },
    /// Sets one property of the `style` object, or takes it away. A new one
    /// goes last; one that is there keeps its place.
    Style {
        /// An element, `img` or `svg`.
        node: NodeId,
        /// Its name as in JSON: `fontSize`.
        property: String,
        /// Its value; `None` takes it away.
        value: Option<StyleValue>,
    },
    /// Adds a node, with all in it.
    Insert {
        /// The element it goes in.
        parent: NodeId,
        /// The child of `parent` it goes before; `None` for last.
        before: Option<NodeId>,
        /// The new node.
        child: Box<Node>,
    },
    /// Takes a node away, with all in it.
    Remove {
        /// The node.
        node: NodeId,
    },
    /// Moves a node, with all in it. All keep their identity.
    Move {
        /// The node.
        node: NodeId,
        /// The element it goes in.
        parent: NodeId,
        /// The child of `parent` it goes before; `None` for last.
        before: Option<NodeId>,
    },
}

impl Change {
    /// Sets what a text node reads.
    pub fn text(node: NodeId, text: impl Into<String>) -> Self {
        let text = text.into();
        Self::Text { node, text }
    }

    /// Sets an attribute from its text.
    pub fn attribute(node: NodeId, name: impl Into<String>, value: impl Into<String>) -> Self {
        Self::Attribute {
            node,
            name: name.into(),
            value: Some(value.into()),
        }
    }

    /// Sets a property of the `style` object.
    pub fn style(node: NodeId, property: impl Into<String>, value: impl Into<StyleValue>) -> Self {
        Self::Style {
            node,
            property: property.into(),
            value: Some(value.into()),
        }
    }

    /// Adds a node as the last in `parent`.
    pub fn append(parent: NodeId, child: impl Into<Node>) -> Self {
        Self::Insert {
            parent,
            before: None,
            child: Box::new(child.into()),
        }
    }

    /// Takes a node away.
    pub fn remove(node: NodeId) -> Self {
        Self::Remove { node }
    }
}

/// Where a node is.
#[derive(Clone, Debug, Default)]
struct Slot {
    /// `None` for the root, and for a node taken out.
    parent: Option<NodeId>,
    children: Vec<NodeId>,
}

/// How to take back one change.
enum Undo {
    /// Puts back a node, all but its children.
    Put(NodeId, Node),
    /// Takes out a node that was added.
    TakeOut(NodeId),
    /// Puts back a node that was removed, in this parent before this child.
    Add(NodeId, Node, NodeId, Option<NodeId>),
    /// Moves a node back.
    Move(NodeId, NodeId, Option<NodeId>),
}

/// A [`Tree`] that is kept and changed. Each node has a [`NodeId`].
///
/// ```
/// use otf_treeframe_nodes::{Change, LiveTree, Node, Tree};
///
/// let mut live = LiveTree::new(Tree::from_json(br##"{"type": "ul", "children": [
///     {"type": "li", "id": "first", "children": [{"type": "#text", "text": "One"}]}]}"##)?);
/// let first = live.find("first").unwrap();
/// let text = live.children(first)[0];
/// live.apply(vec![
///     Change::text(text, "1"),
///     Change::attribute(first, "aria-current", "true"),
/// ])?;
/// assert_eq!(live.node(text), Some(&Node::text("1")));
///
/// // All of them, or none.
/// assert!(live.apply(vec![Change::text(text, "2"), Change::remove(live.root())]).is_err());
/// assert_eq!(live.node(text), Some(&Node::text("1")));
/// # Ok::<(), otf_treeframe_nodes::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct LiveTree {
    tree: Tree,
    limits: Limits,
    root: NodeId,
    slots: HashMap<NodeId, Slot>,
    next: u64,
}

impl LiveTree {
    /// Keeps `tree`, to be changed under the default [`Limits`]. One read
    /// under wider limits needs [`with_limits`](Self::with_limits).
    pub fn new(tree: Tree) -> Self {
        Self::keep(tree, Limits::default())
    }

    /// Keeps `tree`, to be changed under `limits`.
    ///
    /// # Errors
    ///
    /// `ERR_TREEFRAME_LIMIT` if it is past them already.
    pub fn with_limits(tree: Tree, limits: Limits) -> Result<Self, Error> {
        validate::validate(&tree.root, &limits)?;
        Ok(Self::keep(tree, limits))
    }

    fn keep(tree: Tree, limits: Limits) -> Self {
        let mut slots = HashMap::new();
        let mut next = 0;
        let root = number(&tree.root, &mut slots, &mut next);
        Self {
            tree,
            limits,
            root,
            slots,
            next,
        }
    }

    /// The tree as it is now.
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// The root, which stays the same.
    pub fn root(&self) -> NodeId {
        self.root
    }

    /// A node, if it is in the tree.
    pub fn node(&self, id: NodeId) -> Option<&Node> {
        let mut node = &self.tree.root;
        for at in self.places(id)? {
            let Node::Element(element) = node else {
                return None;
            };
            node = element.children.get(at)?;
        }
        Some(node)
    }

    /// The element a node is in; `None` for the root and for what is not in
    /// the tree.
    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.slots.get(&id)?.parent
    }

    /// The nodes in a node, in order. An `svg`'s shapes are not nodes.
    pub fn children(&self, id: NodeId) -> &[NodeId] {
        self.slots.get(&id).map_or(&[], |slot| &slot.children)
    }

    /// The node whose `id` attribute this is.
    pub fn find(&self, id: &str) -> Option<NodeId> {
        self.walk()
            .find(|(_, node)| node.id() == Some(id))
            .map(|(at, _)| at)
    }

    /// Every node in document order.
    pub fn walk(&self) -> impl Iterator<Item = (NodeId, &Node)> {
        let mut stack = vec![(self.root, &self.tree.root)];
        std::iter::from_fn(move || {
            let (id, node) = stack.pop()?;
            if let Node::Element(element) = node {
                let children = self.children(id).iter().copied();
                stack.extend(children.zip(&element.children).rev());
            }
            Some((id, node))
        })
    }

    /// Makes `changes`, in order: all of them, or on an error none. The tree
    /// is checked as [`Tree::with_limits`] does after the last, so it may
    /// break a rule between two of them (an `id` used twice, a link to
    /// nothing).
    ///
    /// Gives the identity of each [`Change::Insert`]'s node, in order;
    /// [`children`](Self::children) has those of the nodes in it.
    ///
    /// # Errors
    ///
    /// `ERR_TREEFRAME_INVALID` for a change that cannot be made: a node that
    /// is not in the tree, a child for a node that holds none, the root moved
    /// or removed, a node moved into itself. Attributes and the tree they
    /// leave have the errors they have in JSON.
    pub fn apply(
        &mut self,
        changes: impl IntoIterator<Item = Change>,
    ) -> Result<Vec<NodeId>, Error> {
        let mut undo = Vec::new();
        let mut added = Vec::new();
        let mut gone = Vec::new();
        let mut result = Ok(());
        for (number, change) in changes.into_iter().enumerate() {
            result = self.change(number, change, &mut undo, &mut added, &mut gone);
            if result.is_err() {
                break;
            }
        }
        match result.and_then(|()| validate::validate(&self.tree.root, &self.limits)) {
            Ok(()) => {
                gone.into_iter().for_each(|id| self.forget(id));
                Ok(added)
            }
            Err(error) => {
                for step in undo.into_iter().rev() {
                    self.take_back(step);
                }
                added.into_iter().for_each(|id| self.forget(id));
                Err(error)
            }
        }
    }

    /// Makes one change, or on an error nothing.
    fn change(
        &mut self,
        number: usize,
        change: Change,
        undo: &mut Vec<Undo>,
        added: &mut Vec<NodeId>,
        gone: &mut Vec<NodeId>,
    ) -> Result<(), Error> {
        match change {
            Change::Text { node, text } => {
                let path = self.path(number, node)?;
                let Some(Node::Text(Text::Literal(old))) = self.node_mut(node) else {
                    return Err(Error::invalid("only a #text node's text can be set").at(&path));
                };
                let old = std::mem::replace(old, text);
                undo.push(Undo::Put(node, Node::text(old)));
            }
            Change::Attribute { node, name, value } => {
                self.edit(number, node, undo, |node| {
                    convert::set_attribute(node, &name, value)
                })?;
            }
            Change::Style {
                node,
                property,
                value,
            } => self.edit(number, node, undo, |node| set_style(node, property, value))?,
            Change::Insert {
                parent,
                before,
                child,
            } => {
                self.takes(number, parent, before)?;
                let id = self::number(&child, &mut self.slots, &mut self.next);
                added.push(id);
                self.attach(id, *child, parent, before);
                undo.push(Undo::TakeOut(id));
            }
            Change::Remove { node } => {
                let path = self.path(number, node)?;
                let Some((old, parent, before)) = self.detach(node) else {
                    return Err(Error::invalid("the root cannot be removed").at(&path));
                };
                undo.push(Undo::Add(node, old, parent, before));
                gone.push(node);
            }
            Change::Move {
                node,
                parent,
                before,
            } => {
                let path = self.path(number, node)?;
                self.takes(number, parent, before)?;
                let mut around = Some(parent);
                while let Some(id) = around {
                    if id == node {
                        return Err(Error::invalid("a node cannot move into itself").at(&path));
                    }
                    around = self.parent(id);
                }
                let Some((moved, old_parent, old_before)) = self.detach(node) else {
                    return Err(Error::invalid("the root cannot be moved").at(&path));
                };
                // Before itself is where it is.
                let before = if before == Some(node) {
                    old_before
                } else {
                    before
                };
                self.attach(node, moved, parent, before);
                undo.push(Undo::Move(node, old_parent, old_before));
            }
        }
        Ok(())
    }

    fn take_back(&mut self, step: Undo) {
        match step {
            Undo::Put(id, mut old) => {
                if let Some(node) = self.node_mut(id) {
                    if let (Node::Element(now), Node::Element(old)) = (&mut *node, &mut old) {
                        old.children = std::mem::take(&mut now.children);
                    }
                    *node = old;
                }
            }
            Undo::TakeOut(id) => {
                self.detach(id);
            }
            Undo::Add(id, node, parent, before) => self.attach(id, node, parent, before),
            Undo::Move(id, parent, before) => {
                if let Some((node, ..)) = self.detach(id) {
                    self.attach(id, node, parent, before);
                }
            }
        }
    }

    /// Changes a node's attributes, keeping the old ones for undoing.
    fn edit(
        &mut self,
        number: usize,
        id: NodeId,
        undo: &mut Vec<Undo>,
        change: impl FnOnce(&mut Node) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let path = self.path(number, id)?;
        let Some(node) = self.node_mut(id) else {
            return Err(unknown(number));
        };
        // Without its children, which stay.
        let children = match node {
            Node::Element(element) => std::mem::take(&mut element.children),
            _ => Vec::new(),
        };
        let old = node.clone();
        let result = change(node);
        if result.is_err() {
            node.clone_from(&old);
        }
        if let Node::Element(element) = node {
            element.children = children;
        }
        result.map_err(|e| e.at(&path))?;
        undo.push(Undo::Put(id, old));
        Ok(())
    }

    /// Whether `parent` takes a child before `before`.
    fn takes(&self, number: usize, parent: NodeId, before: Option<NodeId>) -> Result<(), Error> {
        let path = self.path(number, parent)?;
        if !matches!(self.node(parent), Some(Node::Element(_))) {
            return Err(Error::invalid("only an element holds nodes").at(&path));
        }
        if before.is_some_and(|id| !self.children(parent).contains(&id)) {
            return Err(Error::invalid(format!(
                "change {number}: \"before\" is not a child of the parent"
            ))
            .at(&path));
        }
        Ok(())
    }

    /// The way to a node from the root: its place in each parent.
    fn places(&self, id: NodeId) -> Option<Vec<usize>> {
        let mut places = Vec::new();
        let mut at = id;
        while at != self.root {
            let parent = self.parent(at)?;
            places.push(self.children(parent).iter().position(|c| *c == at)?);
            at = parent;
        }
        places.reverse();
        Some(places)
    }

    fn node_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        let places = self.places(id)?;
        let mut node = &mut self.tree.root;
        for at in places {
            let Node::Element(element) = node else {
                return None;
            };
            node = element.children.get_mut(at)?;
        }
        Some(node)
    }

    /// Where a node is, for errors; an error if it is nowhere.
    fn path(&self, number: usize, id: NodeId) -> Result<NodePath, Error> {
        let places = self.places(id).ok_or_else(|| unknown(number))?;
        let mut node = &self.tree.root;
        let mut path = NodePath::new();
        path.push(Segment::root(node.name()).with_id(node.id()));
        for at in places {
            let Node::Element(element) = node else { break };
            let Some(child) = element.children.get(at) else {
                break;
            };
            let same = element.children.iter().take(at + 1);
            let index = same.filter(|c| c.name() == child.name()).count();
            path.push(Segment::child(child.name(), index).with_id(child.id()));
            node = child;
        }
        Ok(path)
    }

    /// Takes a node out, keeping the slots of what is in it. Gives it, its
    /// parent and the child that was after it; `None` for the root.
    fn detach(&mut self, id: NodeId) -> Option<(Node, NodeId, Option<NodeId>)> {
        let parent = self.parent(id)?;
        let at = self.children(parent).iter().position(|c| *c == id)?;
        let Some(Node::Element(element)) = self.node_mut(parent) else {
            return None;
        };
        if at >= element.children.len() {
            return None;
        }
        let node = element.children.remove(at);
        let siblings = &mut self.slots.get_mut(&parent)?.children;
        siblings.remove(at);
        let after = siblings.get(at).copied();
        self.slots.get_mut(&id)?.parent = None;
        Some((node, parent, after))
    }

    /// Puts a node with slots in `parent`, before its child `before` or last.
    fn attach(&mut self, id: NodeId, node: Node, parent: NodeId, before: Option<NodeId>) {
        let siblings = self.children(parent);
        let at = before
            .and_then(|b| siblings.iter().position(|c| *c == b))
            .unwrap_or(siblings.len());
        if let Some(Node::Element(element)) = self.node_mut(parent) {
            element.children.insert(at, node);
        }
        if let Some(slot) = self.slots.get_mut(&parent) {
            slot.children.insert(at, id);
        }
        if let Some(slot) = self.slots.get_mut(&id) {
            slot.parent = Some(parent);
        }
    }

    /// Drops the slots of a node that was taken out, and of all in it.
    fn forget(&mut self, id: NodeId) {
        let mut stack = vec![id];
        while let Some(id) = stack.pop() {
            stack.extend(self.slots.remove(&id).unwrap_or_default().children);
        }
    }
}

fn unknown(number: usize) -> Error {
    Error::invalid(format!(
        "change {number} names a node that is not in the tree"
    ))
}

/// Gives `node` and all in it an identity, in document order.
fn number(node: &Node, slots: &mut HashMap<NodeId, Slot>, next: &mut u64) -> NodeId {
    let first = NodeId(*next);
    let mut stack = vec![(node, None)];
    while let Some((node, parent)) = stack.pop() {
        let id = NodeId(*next);
        *next += 1;
        slots.insert(
            id,
            Slot {
                parent,
                children: Vec::new(),
            },
        );
        if let Some(slot) = parent.and_then(|p| slots.get_mut(&p)) {
            slot.children.push(id);
        }
        if let Node::Element(element) = node {
            stack.extend(element.children.iter().rev().map(|c| (c, Some(id))));
        }
    }
    first
}

fn set_style(node: &mut Node, property: String, value: Option<StyleValue>) -> Result<(), Error> {
    let name = node.name().to_owned();
    let Some(props) = node.props_mut() else {
        return Err(Error::invalid(format!("{name} has no style")));
    };
    let at = props.style.iter().position(|(key, _)| *key == property);
    match (at.and_then(|at| props.style.get_mut(at)), value) {
        (Some((_, old)), Some(value)) => *old = value,
        (None, Some(value)) => props.style.push((property, value)),
        (_, None) => props.style.retain(|(key, _)| *key != property),
    }
    Ok(())
}
