//! [`LiveTree`]: identities, each change, and changes that fail.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use otf_treeframe_nodes::{Change, Limits, LiveTree, Node, NodeId, Tree};

const TREE: &str = r##"{"type": "div", "children": [
    {"type": "h1", "id": "title", "children": [{"type": "#text", "text": "Orders"}]},
    {"type": "ul", "id": "list", "children": [
        {"type": "li", "id": "a", "children": [{"type": "#text", "text": "A"}]},
        {"type": "li", "id": "b", "children": [{"type": "#text", "text": "B"}]},
        {"type": "li", "id": "c"}]},
    {"type": "a", "id": "link", "href": "#title"},
    {"type": "img", "id": "photo", "src": "photo.png"},
    {"type": "svg", "id": "icon", "viewBox": "0 0 24 24", "children": [
        {"type": "circle", "cx": 12, "cy": 12, "r": 10}]}]}"##;

fn live() -> LiveTree {
    LiveTree::new(tree(TREE))
}

fn tree(json: &str) -> Tree {
    Tree::from_json(json.as_bytes()).unwrap()
}

fn id(live: &LiveTree, name: &str) -> NodeId {
    live.find(name).unwrap()
}

/// The `id`s of the list's items.
fn items(live: &LiveTree) -> Vec<&str> {
    let list = live.children(id(live, "list"));
    list.iter()
        .map(|i| live.node(*i).unwrap().id().unwrap_or("-"))
        .collect()
}

fn move_to(node: NodeId, parent: NodeId, before: Option<NodeId>) -> Change {
    Change::Move {
        node,
        parent,
        before,
    }
}

/// `changes` fail with this, and leave everything as it was.
fn fails(live: &mut LiveTree, changes: Vec<Change>, message: &str) {
    let before: Vec<(NodeId, Node)> = live.walk().map(|(i, n)| (i, n.clone())).collect();
    let error = live.apply(changes).unwrap_err().to_string();
    assert!(error.contains(message), "{error}\nnot: {message}");
    let after: Vec<(NodeId, Node)> = live.walk().map(|(i, n)| (i, n.clone())).collect();
    assert_eq!(before, after, "{message}");
    for (i, _) in &after {
        for child in live.children(*i) {
            assert_eq!(live.parent(*child), Some(*i));
        }
    }
}

#[test]
fn nodes_keep_their_identity_through_changes_around_them() {
    let mut live = live();
    let (a, b, c) = (id(&live, "a"), id(&live, "b"), id(&live, "c"));
    let text = live.children(b)[0];
    let list = id(&live, "list");
    live.apply([move_to(c, list, Some(a)), Change::remove(a)])
        .unwrap();
    assert_eq!(items(&live), ["c", "b"]);
    assert_eq!((id(&live, "b"), id(&live, "c")), (b, c));
    assert_eq!(live.node(text), Some(&Node::text("B")));
    assert_eq!((live.parent(text), live.parent(b)), (Some(b), Some(list)));
    assert_eq!(live.node(a), None);
    assert_eq!((live.parent(a), live.children(a)), (None, &[][..]));

    // Never given again, not even to the same node put back.
    let old = tree(r#"{"type": "li", "id": "a"}"#).into_root();
    let added = live.apply([Change::append(list, old)]).unwrap();
    assert_eq!(added, [id(&live, "a")]);
    assert_ne!(added[0], a);
}

#[test]
fn moves_go_before_a_child_last_or_nowhere() {
    let mut live = live();
    let list = id(&live, "list");
    let (a, b, c) = (id(&live, "a"), id(&live, "b"), id(&live, "c"));
    let mut order = |node, before| {
        live.apply([move_to(node, list, before)]).unwrap();
        items(&live).join("")
    };
    assert_eq!(order(c, Some(b)), "acb");
    assert_eq!(order(a, None), "cba");
    assert_eq!(order(b, Some(b)), "cba", "before itself");
    assert_eq!(order(b, Some(a)), "cba", "where it is");
    assert_eq!(order(a, Some(c)), "acb");

    let root = live.root();
    let title = id(&live, "title");
    live.apply([move_to(b, root, Some(title))]).unwrap();
    assert_eq!(live.children(root)[0], b);
    assert_eq!(items(&live), ["a", "c"]);
}

#[test]
fn inserted_nodes_are_given_in_order_with_what_they_hold() {
    let mut live = live();
    let list = id(&live, "list");
    let b = id(&live, "b");
    let item = |name: &str| {
        let json = format!(
            r##"{{"type": "li", "id": "{name}", "children": [{{"type": "#text", "text": "{name}"}}]}}"##
        );
        tree(&json).into_root()
    };
    let insert = |name| Change::Insert {
        parent: list,
        before: Some(b),
        child: Box::new(item(name)),
    };
    let added = live
        .apply([insert("x"), insert("y"), Change::append(list, item("z"))])
        .unwrap();
    assert_eq!(items(&live), ["a", "x", "y", "b", "c", "z"]);
    assert_eq!(added, [id(&live, "x"), id(&live, "y"), id(&live, "z")]);
    let text = live.children(added[1])[0];
    assert_eq!(live.node(text), Some(&Node::text("y")));
}

/// Setting an attribute gives the node JSON gives with it, and taking it away
/// the one without.
#[test]
fn attributes_read_as_in_json() {
    for (open, name, value) in [
        (r#""type": "div""#, "className", "p-4"),
        (r#""type": "div""#, "id", "x"),
        (r#""type": "p""#, "dir", "rtl"),
        (r#""type": "p""#, "lang", "he"),
        (r#""type": "div""#, "role", "button"),
        (r#""type": "div""#, "aria-label", "Close"),
        (r#""type": "div""#, "aria-description", "It closes"),
        (r#""type": "div""#, "aria-hidden", "true"),
        (r#""type": "div""#, "aria-disabled", "false"),
        (r#""type": "div""#, "aria-checked", "mixed"),
        (r#""type": "div""#, "aria-expanded", "true"),
        (r#""type": "div""#, "aria-selected", "true"),
        (r#""type": "div""#, "aria-pressed", "false"),
        (r#""type": "div""#, "aria-current", "page"),
        (r#""type": "a""#, "href", "https://example.com/"),
        (r#""type": "td""#, "colSpan", "2"),
        (r#""type": "td""#, "rowspan", "0"),
        (r#""type": "th""#, "scope", "row"),
        (r#""type": "img", "src": "a""#, "alt", "A cat"),
        (r#""type": "img", "src": "a""#, "className", "p-4"),
        (r#""type": "svg""#, "viewBox", "0 0 8 8"),
        (r#""type": "svg""#, "width", "24"),
        (r#""type": "svg""#, "height", "24"),
        (r#""type": "svg""#, "alt", "A cat"),
        (r#""type": "svg""#, "fill", "none"),
        (r#""type": "svg""#, "stroke", "red"),
        (r#""type": "svg""#, "stroke-width", "2"),
        (r#""type": "svg""#, "strokeLinecap", "round"),
        (r#""type": "svg""#, "stroke-linejoin", "bevel"),
        (r#""type": "svg""#, "role", "img"),
    ] {
        let without = tree(&format!("{{{open}}}"));
        let with = tree(&format!(r#"{{{open}, "{name}": "{value}"}}"#));
        assert_ne!(without, with, "{name}");
        let mut live = LiveTree::new(without.clone());
        let root = live.root();
        live.apply([Change::attribute(root, name, value)]).unwrap();
        assert_eq!(live.tree(), &with, "{name}");
        live.apply([Change::Attribute {
            node: root,
            name: name.to_owned(),
            value: None,
        }])
        .unwrap();
        assert_eq!(live.tree(), &without, "{name} taken away");
    }
    let mut live = live();
    let photo = id(&live, "photo");
    live.apply([Change::attribute(photo, "src", "other.png")])
        .unwrap();
    let Some(Node::Image(image)) = live.node(photo) else {
        unreachable!()
    };
    assert_eq!(
        image.src,
        otf_treeframe_nodes::ImageSource::Key("other.png".into())
    );
}

#[test]
fn attributes_leave_children_and_other_attributes_alone() {
    let mut live = live();
    let link = id(&live, "link");
    let list = id(&live, "list");
    live.apply([
        Change::attribute(link, "className", "p-4"),
        Change::attribute(list, "className", "p-4"),
    ])
    .unwrap();
    assert_eq!(live.find("link"), Some(link));
    let Some(Node::Element(e)) = live.node(link) else {
        unreachable!()
    };
    assert!(e.href.is_some());
    assert_eq!(items(&live), ["a", "b", "c"]);
}

#[test]
fn style_properties_are_set_in_place_and_taken_away() {
    let mut live = live();
    let list = id(&live, "list");
    let styles = |live: &LiveTree| {
        let props = live.node(list).unwrap().props().unwrap();
        let keys = props.style.iter().map(|(k, _)| k.clone());
        keys.collect::<Vec<_>>().join(" ")
    };
    live.apply([
        Change::style(list, "margin", 4.0),
        Change::style(list, "marginTop", "2px"),
        Change::style(list, "margin", 8.0),
    ])
    .unwrap();
    assert_eq!(styles(&live), "margin marginTop");
    live.apply([Change::Style {
        node: list,
        property: "margin".into(),
        value: None,
    }])
    .unwrap();
    assert_eq!(styles(&live), "marginTop");
}

/// All the changes before the one that fails are taken back.
#[test]
fn a_failing_change_takes_back_all_of_them() {
    let mut live = live();
    let (root, list) = (live.root(), id(&live, "list"));
    let (a, b) = (id(&live, "a"), id(&live, "b"));
    let text = live.children(a)[0];
    let icon = id(&live, "icon");
    let all = |last: Change| {
        vec![
            Change::text(text, "changed"),
            Change::attribute(list, "className", "p-4"),
            Change::style(a, "color", "red"),
            Change::append(list, Node::text("new")),
            move_to(b, root, None),
            Change::append(b, Node::text("in what moved")),
            Change::remove(a),
            last,
        ]
    };
    for (last, message) in [
        (Change::remove(root), "the root cannot be removed at div"),
        (Change::text(a, "x"), "change 7 names a node that is not in"),
        (
            Change::text(list, "x"),
            "only a #text node's text can be set at div > ul#list",
        ),
        (
            Change::append(icon, Node::text("x")),
            "only an element holds nodes at div > svg#icon",
        ),
        (
            Change::append(text, Node::text("x")),
            "change 7 names a node",
        ),
        (move_to(root, list, None), "a node cannot move into itself"),
        (move_to(list, list, None), "a node cannot move into itself"),
        (move_to(list, root, Some(a)), "\"before\" is not a child"),
        (Change::attribute(list, "id", "b"), "id \"b\" is used twice"),
        (Change::attribute(list, "id", ""), "\"id\" is empty"),
        (
            Change::attribute(list, "href", "#b"),
            "property \"href\" on <ul>",
        ),
        (
            Change::attribute(list, "onclick", "x"),
            "ERR_TREEFRAME_UNSUPPORTED: property \"onclick\"",
        ),
        (
            Change::attribute(list, "aria-live", "polite"),
            "ERR_TREEFRAME_UNSUPPORTED",
        ),
        (
            Change::attribute(list, "aria-checked", "yes"),
            "must be one of true, false, mixed",
        ),
        (
            Change::attribute(list, "style", "color: red"),
            "\"style\" is not set as an attribute",
        ),
        (
            Change::attribute(icon, "viewBox", "0 0"),
            "must be four numbers",
        ),
        (
            Change::attribute(icon, "width", "-1"),
            "must not be negative",
        ),
        (
            Change::style(list, "width", f64::NAN),
            "is not a finite number",
        ),
        (Change::style(list, "", 1.0), "a style key is empty"),
        (
            Change::remove(id(&live, "title")),
            "link to \"#title\" matches no id",
        ),
    ] {
        fails(&mut live, all(last), message);
    }
    let photo = id(&live, "photo");
    let no_src = Change::Attribute {
        node: photo,
        name: "src".into(),
        value: None,
    };
    fails(&mut live, vec![no_src], "<img> needs \"src\"");
    let of_text = Change::attribute(text, "id", "x");
    fails(&mut live, vec![of_text], "#text has no attributes");
    let of_text = Change::style(text, "color", "red");
    fails(&mut live, vec![of_text], "#text has no style");
    let line = tree(r#"{"type": "div", "children": [{"type": "br"}]}"#);
    let mut line = LiveTree::new(line);
    let br = line.children(line.root())[0];
    fails(
        &mut line,
        vec![Change::append(br, Node::text("x"))],
        "<br> cannot have children",
    );
}

/// Only the tree they leave has to keep the rules.
#[test]
fn changes_may_break_a_rule_between_them() {
    let mut live = live();
    let (title, link) = (id(&live, "title"), id(&live, "link"));
    let (a, b) = (id(&live, "a"), id(&live, "b"));
    live.apply([
        Change::attribute(a, "id", "b"),
        Change::attribute(b, "id", "a"),
        Change::remove(title),
        Change::remove(link),
    ])
    .unwrap();
    assert_eq!((id(&live, "b"), id(&live, "a")), (a, b));
}

#[test]
fn limits_hold_after_changes() {
    // The tree has 13 nodes, the svg's shape included.
    let mut limits = Limits::default();
    limits.max_nodes = 14;
    let mut live = LiveTree::with_limits(tree(TREE), limits.clone()).unwrap();
    let root = live.root();
    let add = || Change::append(root, Node::text("x"));
    live.apply([add()]).unwrap();
    fails(&mut live, vec![add()], "ERR_TREEFRAME_LIMIT");
    let link = id(&live, "link");
    live.apply([Change::remove(link), add()]).unwrap();
    limits.max_nodes = 3;
    assert!(LiveTree::with_limits(tree(TREE), limits).is_err());
}
