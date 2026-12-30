//! [`Document`]: whatever was changed, its frames are those a new tree gives.
#![cfg(all(feature = "raster", feature = "svg", feature = "tailwind"))]
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::print_stdout
)]

mod documents;

use otf_treeframe::{
    Aria, CancelToken, Change, ComposeOptions, Document, Frame, ImageFormat, ImageOptions, Node,
    NodeId, Resources, Role, Tree, compose,
};
use otf_treeframe_nodes::{Element, Props, Tag};

/// Edits in all, by as many threads.
const EDITS: usize = 10_800;
const THREADS: u64 = 6;

fn tree(json: &str) -> Tree {
    Tree::from_json(json.as_bytes()).unwrap()
}

/// SplitMix64.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn of<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.below(all.len())]
    }
}

/// The test's own copy of the tree, changed by its own code: a node without
/// its children, which are beside it, and the identity it must keep.
struct Model {
    id: NodeId,
    node: Node,
    children: Vec<Model>,
}

impl Model {
    /// Reads the identities `document` gave a node it was just given.
    fn new(document: &Document, id: NodeId, node: &Node) -> Self {
        let mut node = node.clone();
        let inner = match &mut node {
            Node::Element(e) => std::mem::take(&mut e.children),
            _ => Vec::new(),
        };
        let ids = document.children(id);
        assert_eq!(ids.len(), inner.len());
        let children = (ids.iter().zip(&inner))
            .map(|(id, node)| Self::new(document, *id, node))
            .collect();
        Self { id, node, children }
    }

    fn tree(&self) -> Node {
        let mut node = self.node.clone();
        if let Node::Element(e) = &mut node {
            e.children = self.children.iter().map(Self::tree).collect();
        }
        node
    }

    /// Every node's place, as the child to take at each step from the root.
    fn places(&self) -> Vec<Vec<usize>> {
        let mut out = vec![vec![]];
        for (i, child) in self.children.iter().enumerate() {
            for mut place in child.places() {
                place.insert(0, i);
                out.push(place);
            }
        }
        out
    }

    fn at(&mut self, place: &[usize]) -> &mut Self {
        place.iter().fold(self, |m, i| &mut m.children[*i])
    }

    fn check(&self, document: &Document, parent: Option<NodeId>) {
        assert_eq!(document.parent(self.id), parent);
        let ids: Vec<_> = self.children.iter().map(|c| c.id).collect();
        assert_eq!(document.children(self.id), ids);
        for child in &self.children {
            child.check(document, Some(self.id));
        }
    }
}

const START: &str = r##"{"type": "div", "className": "p-2 text-sm", "children": [
    {"type": "h2", "children": [{"type": "#text", "text": "Orders"}]},
    {"type": "ul", "children": [
        {"type": "li", "children": [{"type": "#text", "text": "First"}]},
        {"type": "li", "children": [{"type": "#text", "text": "Second"}]}]},
    {"type": "p", "children": [{"type": "#text", "text": "Three are "},
        {"type": "b", "children": [{"type": "#text", "text": "open"}]}]}]}"##;

/// What gets added.
const PARTS: &[&str] = &[
    r##"{"type": "p", "children": [{"type": "#text", "text": "One more line of words"}]}"##,
    r##"{"type": "span", "className": "bg-amber-200 px-1", "children": [{"type": "#text", "text": "note"}]}"##,
    r##"{"type": "div", "className": "flex gap-1", "children": [
        {"type": "div", "className": "h-4 w-4 rounded-full bg-indigo-600"},
        {"type": "span", "children": [{"type": "#text", "text": "Ready"}]}]}"##,
    r##"{"type": "table", "children": [{"type": "tr", "children": [
        {"type": "td", "className": "border", "children": [{"type": "#text", "text": "A"}]},
        {"type": "td", "className": "border", "children": [{"type": "#text", "text": "12"}]}]}]}"##,
    r##"{"type": "ol", "children": [{"type": "li", "children": [{"type": "#text", "text": "x"}]}]}"##,
    r##"{"type": "img", "src": "avatar.png", "alt": "A face", "className": "h-6 w-6"}"##,
    r##"{"type": "svg", "viewBox": "0 0 8 8", "width": 8, "height": 8, "children": [
        {"type": "circle", "cx": 4, "cy": 4, "r": 3, "fill": "red"}]}"##,
    r##"{"type": "br"}"##,
    r##"{"type": "div", "role": "button", "children": [{"type": "#text", "text": "Save"}]}"##,
];

const WORDS: &[&str] = &[
    "",
    " ",
    "Paid",
    "a longer piece of text",
    "1,234.50",
    "שלום",
    "é",
];
const CLASSES: &[&str] = &[
    "",
    "p-1",
    "flex gap-2",
    "hidden",
    "inline-block border",
    "font-bold text-red-600",
    "absolute top-2 left-4 z-10",
    "overflow-hidden h-6",
    "opacity-50 rotate-3",
    "bg-[url(avatar.png)] bg-cover",
    "bg-linear-to-r from-red-500 to-blue-500 bg-clip-text text-transparent",
    "grid grid-cols-2",
];
const STYLES: &[(&str, &[&str])] = &[
    ("color", &["red", "#0f766e"]),
    ("backgroundColor", &["#fde68a", "transparent"]),
    ("fontSize", &["9px", "20px"]),
    ("width", &["40px", "50%"]),
    ("display", &["block", "inline", "none", "flex"]),
    ("textAlign", &["center", "right"]),
    ("position", &["relative", "absolute"]),
    ("float", &["left"]),
];
const LANGS: &[&str] = &["en", "he", "sr-Latn"];
const ROLES: &[(&str, Role)] = &[
    ("button", Role::Button),
    ("none", Role::Presentation),
    ("group", Role::Group),
];

/// One edit, made to `document` and `model`; whether there was one to make.
fn edit(random: &mut Random, document: &mut Document, model: &mut Model) -> bool {
    let places = model.places();
    let place = random.of(&places).clone();
    let id = model.at(&place).id;
    let is_element = |m: &mut Model, place: &[usize]| matches!(&m.at(place).node, Node::Element(e) if e.tag != Tag::Br);
    let kind = random.below(10);
    // Keeps the tree from growing for ever.
    let kind = if places.len() > 32 { 7 } else { kind };
    match kind {
        0 | 1 => {
            let word = *random.of(WORDS);
            let Node::Text(_) = model.at(&place).node else {
                return false;
            };
            document.apply([Change::text(id, word)]).unwrap();
            model.at(&place).node = Node::text(word);
        }
        2 | 3 => {
            let target = model.at(&place);
            let (name, value) = match random.below(5) {
                0 => ("className", random.of(CLASSES).to_string()),
                1 => ("lang", random.of(LANGS).to_string()),
                2 => ("role", random.of(ROLES).0.to_string()),
                3 => ("aria-label", random.of(WORDS).to_string()),
                _ => ("dir", "rtl".to_string()),
            };
            let given = random.below(3) > 0;
            let Some(props) = props(&mut target.node) else {
                return false;
            };
            let value = given.then_some(value);
            match name {
                "className" => props.class_name = value.clone().unwrap_or_default(),
                "lang" => props.lang = value.clone(),
                "role" => {
                    let role = |v: &String| ROLES.iter().find(|(n, _)| n == v).unwrap().1;
                    props.role = value.as_ref().map(role);
                }
                "aria-label" => {
                    props.aria = Aria::new();
                    props.aria.label = value.clone();
                }
                _ => props.dir = value.as_ref().map(|_| otf_treeframe_nodes::Dir::Rtl),
            }
            let name = name.to_owned();
            let change = Change::Attribute {
                node: id,
                name,
                value,
            };
            document.apply([change]).unwrap();
        }
        4 => {
            let (property, values) = random.of(STYLES);
            let value = random.of(values);
            let given = random.below(4) > 0;
            let Some(props) = props(&mut model.at(&place).node) else {
                return false;
            };
            let had = props.style.iter().position(|(k, _)| k == property);
            match (had, given) {
                (Some(i), true) => props.style[i].1 = (*value).into(),
                (None, true) => props.style.push(((*property).into(), (*value).into())),
                (Some(i), false) => drop(props.style.remove(i)),
                (None, false) => {}
            }
            let change = Change::Style {
                node: id,
                property: (*property).to_owned(),
                value: given.then(|| (*value).into()),
            };
            document.apply([change]).unwrap();
        }
        5 | 6 => {
            if !is_element(model, &place) {
                return false;
            }
            let child = tree(random.of(PARTS)).into_root();
            let target = model.at(&place);
            let at = random.below(target.children.len() + 1);
            let change = Change::Insert {
                parent: id,
                before: target.children.get(at).map(|c| c.id),
                child: Box::new(child.clone()),
            };
            let added = document.apply([change]).unwrap();
            assert_eq!(added.len(), 1);
            let new = Model::new(document, added[0], &child);
            target.children.insert(at, new);
        }
        7 => {
            let Some((last, parent)) = place.split_last() else {
                return false;
            };
            document.apply([Change::remove(id)]).unwrap();
            model.at(parent).children.remove(*last);
            assert!(document.node(id).is_none());
        }
        8 => {
            let to = random.of(&places).clone();
            let Some((last, parent)) = place.split_last() else {
                return false;
            };
            if to.starts_with(&place) || !is_element(model, &to) {
                return false;
            }
            // Among the children it finds there, itself perhaps one.
            let target = model.at(&to);
            let at = random.below(target.children.len() + 1);
            let before = target.children.get(at).map(|c| c.id);
            let to_id = target.id;
            let change = Change::Move {
                node: id,
                parent: to_id,
                before,
            };
            document.apply([change]).unwrap();
            let after = model.at(parent).children.get(last + 1).map(|c| c.id);
            let moved = model.at(parent).children.remove(*last);
            let before = if before == Some(id) { after } else { before };
            let target = find(model, to_id).unwrap();
            let at = before.map_or(target.children.len(), |b| {
                target.children.iter().position(|c| c.id == b).unwrap()
            });
            target.children.insert(at, moved);
        }
        _ => {
            // A change that fails after some that do not.
            let root = document.root();
            let changes = [
                Change::append(root, Node::text("x")),
                Change::style(root, "color", "blue"),
                Change::remove(root),
            ];
            document.apply(changes).unwrap_err();
        }
    }
    true
}

/// Edits away what does not compose, a `float` or a part of a table, so that
/// the edits after it have something to show; whether there was one.
fn mend(document: &mut Document, model: &mut Model) -> bool {
    for place in model.places() {
        let target = model.at(&place);
        let id = target.id;
        let float = |(key, _): &(String, _)| key == "float";
        if let Some(props) = props(&mut target.node)
            && props.style.iter().any(float)
        {
            props.style.retain(|entry| !float(entry));
            let change = Change::Style {
                node: id,
                property: "float".into(),
                value: None,
            };
            document.apply([change]).unwrap();
            return true;
        }
        if let Node::Element(e) = &target.node
            && matches!(e.tag, Tag::Table | Tag::Tr | Tag::Td)
            && let Some((last, parent)) = place.split_last()
        {
            model.at(parent).children.remove(*last);
            document.apply([Change::remove(id)]).unwrap();
            return true;
        }
    }
    false
}

fn props(node: &mut Node) -> Option<&mut Props> {
    match node {
        Node::Element(e) => Some(&mut e.props),
        Node::Image(i) => Some(&mut i.props),
        Node::Vector(v) => Some(&mut v.props),
        Node::Text(_) => None,
    }
}

fn find(model: &mut Model, id: NodeId) -> Option<&mut Model> {
    if model.id == id {
        return Some(model);
    }
    model.children.iter_mut().find_map(|c| find(c, id))
}

/// Every output is the same, byte for byte.
fn assert_same(ours: &Frame, fresh: &Frame) {
    assert_eq!(ours.scene(), fresh.scene());
    assert_eq!(ours.paths(), fresh.paths());
    assert_eq!(ours.access(), fresh.access());
    assert_eq!(ours.places(), fresh.places());
    assert_eq!(
        format!("{:?}", ours.layout()),
        format!("{:?}", fresh.layout())
    );
    assert_eq!(ours.to_svg().unwrap(), fresh.to_svg().unwrap());
    let raw = ImageOptions::new().format(ImageFormat::Rgba);
    assert!(ours.to_image(&raw).unwrap() == fresh.to_image(&raw).unwrap());
    for y in [5.0, 25.0, 45.0, 65.0] {
        for x in [5.0, 30.0, 60.0, 90.0] {
            assert_eq!(ours.element_at(x, y), fresh.element_at(x, y));
        }
    }
}

/// A run of edits from one seed; how many of its trees compose.
fn run(seed: u64, edits: usize, resources: &Resources) -> usize {
    let mut random = Random(seed);
    let options = ComposeOptions::new((100.0, 80.0)).base(otf_treeframe::Base::Tailwind);
    let mut document = Document::new(tree(START));
    let mut model = Model::new(&document, document.root(), document.tree().root());
    let (mut made, mut composed, mut mending) = (0, 0, false);
    while made < edits {
        if !(mending && mend(&mut document, &mut model))
            && !edit(&mut random, &mut document, &mut model)
        {
            continue;
        }
        made += 1;
        let fresh = Tree::new(model.tree()).unwrap();
        assert_eq!(document.tree(), &fresh, "seed {seed}, edit {made}");
        model.check(&document, None);
        let ours = document.compose(resources, &options);
        match (ours, compose(&fresh, resources, &options)) {
            (Ok(ours), Ok(fresh)) => {
                assert_same(&ours, &fresh);
                composed += 1;
                mending = false;
            }
            (Err(ours), Err(fresh)) => {
                assert_eq!(ours, fresh);
                mending = true;
            }
            (ours, fresh) => panic!(
                "seed {seed}, edit {made}: {:?}, {:?}",
                ours.err(),
                fresh.err()
            ),
        }
    }
    composed
}

/// After each of 10,800 random edits (text, attributes, styles, nodes added,
/// removed and moved, changes that fail), every output is what a new tree
/// gives.
#[test]
fn random_edits_give_what_a_new_tree_gives() {
    let resources = documents::resources();
    let edits = EDITS / THREADS as usize;
    let composed: usize = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..THREADS)
            .map(|seed| {
                scope.spawn({
                    let resources = &resources;
                    move || run(seed, edits, resources)
                })
            })
            .collect();
        runs.into_iter().map(|r| r.join().unwrap()).sum()
    });
    println!("{composed} of {EDITS} edits left a tree that composes");
    // The rest have the same error. Too many of them would show little.
    assert!(composed * 5 > EDITS * 4, "{composed} of {EDITS}");
}

/// What a document keeps from its last frame never shows: with other fonts,
/// sizes, limits and text, a frame is what a new document gives.
#[test]
fn a_frame_after_any_change_is_that_of_a_new_document() {
    let json = r##"{"type": "div", "style": {"padding": 4}, "children": [
        {"type": "p", "style": {"fontFamily": "Cantarell"}, "children": [
            {"type": "#text", "text": "one two "},
            {"type": "span", "dir": "rtl", "style": {"fontWeight": 700, "paddingLeft": 3}, "children": [
                {"type": "#text", "text": "three four"}]},
            {"type": "#text", "text": " five"}]},
        {"type": "p", "children": [{"type": "#text", "text": "one two"}]},
        {"type": "p", "children": [{"type": "#text", "text": "one two"}]}]}"##;
    let mut document = Document::new(tree(json));
    let paragraph = document.children(document.root())[1];
    let word = document.children(paragraph)[0];
    let plain = Resources::new();
    let mut added = Resources::new();
    added
        .add_font(include_bytes!("fonts/Cantarell-VF.otf").as_slice())
        .unwrap();
    let options = |width| ComposeOptions::new((width, 80.0));
    let same = |document: &Document, resources: &Resources, options: &ComposeOptions| {
        let fresh = compose(document.tree(), resources, options).unwrap();
        // Once as it was left, once with everything kept.
        for _ in 0..2 {
            assert_same(&document.compose(resources, options).unwrap(), &fresh);
        }
    };
    same(&document, &plain, &options(100.0));
    same(&document, &plain, &options(60.0));
    same(&document, &added, &options(60.0));
    same(&document, &plain, &options(60.0));
    for changes in [
        vec![Change::text(word, "six seven")],
        vec![
            Change::style(paragraph, "letterSpacing", 2.0),
            Change::style(paragraph, "textAlignLast", "right"),
        ],
        vec![Change::attribute(paragraph, "lang", "tr")],
    ] {
        document.apply(changes).unwrap();
        same(&document, &added, &options(100.0));
    }
    // What was laid out under a wide limit is still past a narrow one.
    let mut narrow = options(100.0);
    narrow.max_text_work = 3;
    let error = document.compose(&added, &narrow).unwrap_err();
    let fresh = compose(document.tree(), &added, &narrow).unwrap_err();
    assert_eq!(error.to_string(), fresh.to_string());
    // A frame that was stopped leaves nothing wrong behind.
    let stop = CancelToken::new();
    stop.cancel();
    document
        .compose(&added, &options(100.0).cancel(stop))
        .unwrap_err();
    same(&document, &added, &options(100.0));
    // Clones, and frames from several threads at once.
    let copy = document.clone();
    std::thread::scope(|s| {
        for width in [100.0, 60.0, 80.0] {
            let (document, copy, added) = (&document, &copy, &added);
            s.spawn(move || {
                let fresh = compose(document.tree(), added, &options(width)).unwrap();
                for d in [document, copy] {
                    assert_same(&d.compose(added, &options(width)).unwrap(), &fresh);
                }
            });
        }
    });
}

fn frame(document: &Document) -> Frame {
    let options = ComposeOptions::new((200.0, 100.0));
    document.compose(&Resources::new(), &options).unwrap()
}

#[test]
fn a_frame_says_which_node_each_part_is() {
    let document = Document::new(tree(
        r##"{"type": "div", "children": [
            {"type": "ul", "id": "list", "children": [
                {"type": "li", "children": [{"type": "#text", "text": "One"}]}]},
            {"type": "div", "id": "box", "style": {"height": 20}}]}"##,
    ));
    let made = frame(&document);
    let list = document.find("list").unwrap();
    let item = document.children(list)[0];
    let text = document.children(item)[0];
    let ids: Vec<_> = (0..5).map(|i| made.node_id(i)).collect();
    let boxed = document.find("box");
    assert_eq!(
        ids,
        [Some(document.root()), Some(list), Some(item), boxed, None]
    );
    for (node, role) in [
        (list, Role::List),
        (item, Role::ListItem),
        (text, Role::Text),
    ] {
        let id = made.access_id(node).unwrap();
        assert_eq!(made.access().get(id).unwrap().role, role);
        assert_eq!(made.access_node(id), Some(node));
    }
    assert_eq!(made.access_id(boxed.unwrap()), None, "it means nothing");
    let marker = made.access().marker(2).unwrap();
    assert_eq!(made.access_node(marker), None);
    assert_eq!(made.access_node(made.access().root()), None);

    // `compose` has no identities to give.
    let options = ComposeOptions::new((200.0, 100.0));
    let plain = compose(document.tree(), &Resources::new(), &options).unwrap();
    assert_eq!(plain.node_id(0), None);
    assert_eq!(plain.access_id(list), None);
}

#[test]
fn the_focus_follows_its_node_and_goes_with_it() {
    let mut document = Document::new(tree(
        r##"{"type": "div", "children": [
            {"type": "div", "id": "a", "style": {"height": 10}},
            {"type": "section", "id": "b", "children": [{"type": "#text", "text": "B"}]}]}"##,
    ));
    let (root, a, b) = (
        document.root(),
        document.find("a").unwrap(),
        document.find("b").unwrap(),
    );
    assert_eq!(frame(&document).access().focus(), None);

    document.set_focus(Some(a)).unwrap();
    let focused = |document: &Document| {
        let made = frame(document);
        let id = made.access().focus()?;
        assert_eq!(made.access().get(id).unwrap().role, Role::Generic);
        made.access_node(id)
    };
    assert_eq!(focused(&document), Some(a));
    let into = Change::Move {
        node: a,
        parent: b,
        before: None,
    };
    document.apply([into]).unwrap();
    assert_eq!(focused(&document), Some(a), "moved");

    // It changes no drawing.
    let with = frame(&document);
    document.set_focus(None).unwrap();
    let without = frame(&document);
    assert_eq!(with.scene(), without.scene());
    assert_ne!(with.access(), without.access());

    // A change that fails leaves it; removing what it is in does not.
    document.set_focus(Some(a)).unwrap();
    document
        .apply([Change::remove(b), Change::remove(root)])
        .unwrap_err();
    assert_eq!(document.focus(), Some(a));
    document.apply([Change::remove(b)]).unwrap();
    assert_eq!(document.focus(), None);
    assert!(document.set_focus(Some(a)).is_err(), "gone");
    assert_eq!(frame(&document).access().focus(), None);
}

#[test]
fn what_cannot_have_the_focus() {
    let mut document = Document::new(tree(
        r##"{"type": "div", "children": [{"type": "#text", "text": "x"},
            {"type": "div", "id": "none", "style": {"display": "none"}},
            {"type": "div", "id": "hidden", "aria-hidden": "true"},
            {"type": "svg", "id": "icon", "width": 8, "height": 8},
            {"type": "span", "id": "span", "role": "none", "children": [{"type": "#text", "text": "y"}]}]}"##,
    ));
    let text = document.children(document.root())[0];
    let error = document.set_focus(Some(text)).unwrap_err();
    assert!(error.to_string().contains("text cannot have the focus"));
    let mut role = |id: &str| {
        document.set_focus(document.find(id)).unwrap();
        let made = frame(&document);
        let focus = made.access().focus()?;
        Some(made.access().get(focus).unwrap().role)
    };
    assert_eq!(role("none"), None);
    assert_eq!(role("hidden"), None);
    assert_eq!(role("icon"), Some(Role::Image), "decoration otherwise");
    assert_eq!(role("span"), Some(Role::Generic));
}

/// What is wrong with a style is found when composing, as for a new tree.
#[test]
fn a_bad_style_is_an_error_of_compose_and_can_be_mended() {
    let element = Element::new(Tag::Div).style("float", "left");
    let mut document = Document::new(Tree::new(element.into()).unwrap());
    let options = ComposeOptions::new((20.0, 10.0));
    let error = document.compose(&Resources::new(), &options).unwrap_err();
    assert_eq!(error.subject(), Some("float"));
    let root = document.root();
    let mend = Change::Style {
        node: root,
        property: "float".into(),
        value: None,
    };
    document.apply([mend]).unwrap();
    frame(&document);
}
