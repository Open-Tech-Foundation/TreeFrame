//! [`Frame`]: what [`compose`](crate::compose) returns.

use std::collections::HashMap;
use std::sync::Arc;

use otf_2d_engine_scene::Scene;
use otf_treeframe_layout::{Face, Page};
#[cfg(any(feature = "raster", feature = "svg"))]
use otf_treeframe_nodes::CancelToken;
use otf_treeframe_nodes::{NodeId, NodePath};
use otf_treeframe_paint::{AccessId, AccessTree, Hit, Places, element_at};

/// Which of a [`Document`](crate::Document)'s nodes a frame's are.
#[derive(Debug, Default)]
pub(crate) struct Ids {
    /// Each element's, by its index.
    pub elements: Vec<NodeId>,
    /// Each accessibility node's; a marker, a run and the root have none.
    pub access: Vec<Option<NodeId>>,
    /// The accessibility node of each.
    pub nodes: HashMap<NodeId, AccessId>,
}

/// A tree laid out and painted, with every output.
#[derive(Debug)]
pub struct Frame {
    pub(crate) scene: Scene,
    pub(crate) fonts: Vec<Face>,
    pub(crate) images: Vec<DecodedImage>,
    pub(crate) page: Page,
    pub(crate) paths: Vec<NodePath>,
    pub(crate) access: AccessTree,
    pub(crate) ids: Ids,
    /// Stops the outputs, as it stopped composing.
    #[cfg(any(feature = "raster", feature = "svg"))]
    pub(crate) cancel: CancelToken,
}

impl Frame {
    /// The width, in CSS px.
    pub fn width(&self) -> f32 {
        self.page.width
    }

    /// The height, in CSS px.
    pub fn height(&self) -> f32 {
        self.page.height
    }

    /// The scene, in CSS px, [`width`](Self::width) × [`height`](Self::height),
    /// for any 2D-Engine renderer or writer. Its handles name
    /// [`fonts`](Self::fonts) and [`images`](Self::images).
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// The faces glyph runs use: the scene's `FontRef::new(i)` is `fonts[i]`.
    pub fn fonts(&self) -> &[Face] {
        &self.fonts
    }

    /// The images drawn: the scene's `ImageRef::new(i)` is `images[i]`.
    pub fn images(&self) -> &[DecodedImage] {
        &self.images
    }

    /// The boxes: each with its element, position and size, from
    /// [`Page::root`] down.
    pub fn layout(&self) -> &Page {
        &self.page
    }

    /// Each element's path in the tree, by the index boxes and
    /// [`element_at`](Self::element_at) name it with.
    pub fn paths(&self) -> &[NodePath] {
        &self.paths
    }

    /// The [`Document`](crate::Document)'s node an element is, by the index
    /// boxes and [`element_at`](Self::element_at) name it with. `None` in a
    /// frame of [`compose`](crate::compose), whose tree has no identities.
    pub fn node_id(&self, element: usize) -> Option<NodeId> {
        self.ids.elements.get(element).copied()
    }

    /// The [`Document`](crate::Document)'s node a node of
    /// [`access`](Self::access) is for. The root, a list item's marker and a
    /// run of text have none of their own.
    pub fn access_node(&self, id: AccessId) -> Option<NodeId> {
        self.ids.access.get(id.index()).copied().flatten()
    }

    /// The node of [`access`](Self::access) for a
    /// [`Document`](crate::Document)'s node, if it means something.
    pub fn access_id(&self, node: NodeId) -> Option<AccessId> {
        self.ids.nodes.get(&node).copied()
    }

    /// The topmost element at (`x`, `y`), in CSS px from the top left, as
    /// browsers' `document.elementFromPoint`; `None` where there is none, or
    /// outside the frame. See [`otf_treeframe_paint::element_at`].
    pub fn element_at(&self, x: f32, y: f32) -> Option<Hit<'_>> {
        element_at(&self.page.styles, &self.page.root, &self.paths, x, y)
    }

    /// What the frame means to assistive technology: roles, names and states,
    /// in reading order.
    ///
    /// ```
    /// use otf_treeframe::{ComposeOptions, Resources, Role, Tree, compose};
    ///
    /// let tree = Tree::from_json(br#"{"type": "div", "role": "checkbox",
    ///     "aria-label": "Select all", "aria-checked": "mixed",
    ///     "style": {"width": 16, "height": 16}}"#)?;
    /// let frame = compose(&tree, &Resources::new(), &ComposeOptions::new((200.0, 100.0)))?;
    ///
    /// let (id, node) = frame.access().nodes().nth(1).unwrap();
    /// assert_eq!((node.role, frame.access().name(id)), (Role::Checkbox, "Select all".into()));
    /// assert_eq!(frame.places().bounds(id).map(|b| b.width), Some(16.0));
    /// # Ok::<(), otf_treeframe::Error>(())
    /// ```
    pub fn access(&self) -> &AccessTree {
        &self.access
    }

    /// Where the nodes of [`access`](Self::access) are in the frame, and the
    /// text they show. It goes through the boxes: keep it rather than ask
    /// again.
    pub fn places(&self) -> Places {
        Places::new(&self.access, &self.page.styles, &self.page.root)
    }
}

/// An image, decoded.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct DecodedImage {
    /// Its width, in pixels.
    pub width: u32,
    /// Its height, in pixels.
    pub height: u32,
    /// RGBA, 8 bits a channel, each encoded sRGB value multiplied by alpha:
    /// the form 2D-Engine's `Rgba8Premul` images take in an sRGB scene, as
    /// TreeFrame's are.
    pub pixels: Arc<[u8]>,
    /// The file it came from, when that is a PNG or JPEG that displays as
    /// stored (no EXIF turn): vector output can embed it unchanged.
    pub file: Option<Arc<[u8]>>,
}
