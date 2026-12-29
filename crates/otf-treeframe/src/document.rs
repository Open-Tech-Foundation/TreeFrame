//! [`Document`]: a tree that is kept, changed and composed again.

use otf_treeframe_nodes::{Change, Error, Limits, LiveTree, Node, NodeId, Tree};

use crate::frame::Ids;
use crate::{ComposeOptions, Frame, Resources, compose_focused};
use otf_treeframe_layout::TextCache;

/// A tree that is kept and changed, for interfaces and previews.
///
/// Every node has a [`NodeId`], which stays the same whatever changes around
/// it. [`apply`](Self::apply) makes changes, and [`compose`](Self::compose)
/// gives the frame, which is exactly what [`compose`](crate::compose) gives
/// for the same tree.
///
/// ```
/// use otf_treeframe::{Change, ComposeOptions, Document, Resources, Tree};
///
/// let mut document = Document::new(Tree::from_json(br##"{"type": "div", "children": [
///     {"type": "div", "id": "save", "role": "button", "style": {"width": 80, "height": 24},
///      "children": [{"type": "#text", "text": "Save"}]}]}"##)?);
/// let save = document.find("save").unwrap();
/// document.set_focus(Some(save))?;
/// document.apply(vec![
///     Change::text(document.children(save)[0], "Saved"),
///     Change::attribute(save, "aria-disabled", "true"),
///     Change::style(save, "opacity", 0.5),
/// ])?;
///
/// let options = ComposeOptions::new((200.0, 100.0));
/// let frame = document.compose(&Resources::new(), &options)?;
/// let button = frame.access().focus().unwrap();
/// assert_eq!(frame.access().name(button), "Saved");
/// assert_eq!(frame.access_node(button), Some(save));
/// let hit = frame.element_at(10.0, 10.0).unwrap();
/// assert_eq!(frame.node_id(hit.node), Some(save));
/// # Ok::<(), otf_treeframe::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct Document {
    tree: LiveTree,
    focus: Option<NodeId>,
    /// The last frame's text.
    text: TextCache,
}

impl Document {
    /// Keeps `tree`, to be changed under the default [`Limits`]. One read
    /// under wider limits needs [`with_limits`](Self::with_limits).
    pub fn new(tree: Tree) -> Self {
        Self {
            tree: LiveTree::new(tree),
            focus: None,
            text: TextCache::new(),
        }
    }

    /// Keeps `tree`, to be changed under `limits`.
    ///
    /// # Errors
    ///
    /// `ERR_TREEFRAME_LIMIT` if it is past them already.
    pub fn with_limits(tree: Tree, limits: Limits) -> Result<Self, Error> {
        Ok(Self {
            tree: LiveTree::with_limits(tree, limits)?,
            focus: None,
            text: TextCache::new(),
        })
    }

    /// The tree as it is now: for [`validate`](crate::validate), say.
    pub fn tree(&self) -> &Tree {
        self.tree.tree()
    }

    /// The root, which stays the same.
    pub fn root(&self) -> NodeId {
        self.tree.root()
    }

    /// A node, if it is in the tree.
    pub fn node(&self, id: NodeId) -> Option<&Node> {
        self.tree.node(id)
    }

    /// The element a node is in; `None` for the root and for what is not in
    /// the tree.
    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.tree.parent(id)
    }

    /// The nodes in a node, in order, text included. An `svg`'s shapes are
    /// not nodes.
    pub fn children(&self, id: NodeId) -> &[NodeId] {
        self.tree.children(id)
    }

    /// The node whose `id` attribute this is.
    pub fn find(&self, id: &str) -> Option<NodeId> {
        self.tree.find(id)
    }

    /// Makes `changes`, in order: all of them, or on an error none. Gives the
    /// identity of each inserted node. The focus is lost with the node it is
    /// on. See [`LiveTree::apply`].
    ///
    /// Styles are read by [`compose`](Self::compose), so a class or property
    /// that is not supported is an error there, as it is for a new tree.
    ///
    /// # Errors
    ///
    /// `ERR_TREEFRAME_INVALID`, `ERR_TREEFRAME_UNSUPPORTED` or
    /// `ERR_TREEFRAME_LIMIT`: a change that cannot be made, or one that
    /// leaves a tree that breaks a rule.
    pub fn apply(
        &mut self,
        changes: impl IntoIterator<Item = Change>,
    ) -> Result<Vec<NodeId>, Error> {
        let added = self.tree.apply(changes)?;
        self.focus = self.focus.filter(|id| self.tree.node(*id).is_some());
        Ok(added)
    }

    /// The element with the focus.
    pub fn focus(&self) -> Option<NodeId> {
        self.focus
    }

    /// Puts the focus on an element, or on none. It changes no drawing:
    /// [`AccessTree::focus`](crate::AccessTree::focus) passes it on.
    ///
    /// # Errors
    ///
    /// `ERR_TREEFRAME_INVALID` for text, or a node that is not in the tree.
    pub fn set_focus(&mut self, focus: Option<NodeId>) -> Result<(), Error> {
        if let Some(id) = focus {
            match self.node(id) {
                None => {
                    return Err(Error::invalid(
                        "the focus is on a node that is not in the tree",
                    ));
                }
                Some(Node::Text(_)) => {
                    return Err(Error::invalid("text cannot have the focus"));
                }
                Some(_) => {}
            }
        }
        self.focus = focus;
        Ok(())
    }

    /// Styles the tree as it is now, lays it out and paints it: the frame
    /// [`compose`](crate::compose) gives, with the focus and each node's
    /// identity ([`Frame::node_id`], [`Frame::access_node`]).
    ///
    /// # Errors
    ///
    /// As [`compose`](crate::compose)'s.
    pub fn compose(&self, resources: &Resources, options: &ComposeOptions) -> Result<Frame, Error> {
        let (mut elements, mut texts) = (Vec::new(), Vec::new());
        for (id, node) in self.tree.walk() {
            match node {
                Node::Text(_) => texts.push(id),
                _ => elements.push(id),
            }
        }
        let focus = self
            .focus
            .and_then(|focus| elements.iter().position(|id| *id == focus));
        let mut frame = compose_focused(self.tree(), resources, options, focus, Some(&self.text))?;
        let access = &frame.access;
        let nodes: Vec<_> = (elements.iter().enumerate())
            .filter_map(|(i, id)| Some((*id, access.of(i)?)))
            .chain((texts.iter().enumerate()).filter_map(|(i, id)| Some((*id, access.of_text(i)?))))
            .collect();
        let mut of = vec![None; access.nodes().count()];
        for (id, at) in &nodes {
            if let Some(slot) = of.get_mut(at.index()) {
                *slot = Some(*id);
            }
        }
        frame.ids = Ids {
            elements,
            access: of,
            nodes: nodes.into_iter().collect(),
        };
        Ok(frame)
    }
}
