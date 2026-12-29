//! The accessibility tree: what a tree means, in what order, and where.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use otf_treeframe_layout::{Fonts, Fragment, LayoutOptions, Page, fragment, layout, layout_fixed};
use otf_treeframe_nodes::{
    Current, Error, Fields, HeaderScope, Href, ImageSource, Limits, Role, RowGroup, Toggle, Tree,
};
use otf_treeframe_paint::{AccessId, AccessTree, Places, Step};
use otf_treeframe_style::{Base, Media, Styles, Theme, compute};

const FONT: &[u8] = include_bytes!("../../otf-treeframe/tests/fonts/Cantarell-VF.otf");

struct Read {
    tree: Tree,
    styles: Styles,
    access: AccessTree,
}

fn read(json: &str) -> Read {
    let fields = Fields::new(["Page"]);
    let tree = Tree::from_json_with(json.as_bytes(), &Limits::new(), &fields).unwrap();
    let media = Media::new(200.0, 100.0);
    let styles = compute(&tree, &Theme::new(), Base::Browser, media).unwrap();
    let access = AccessTree::new(&tree, styles.as_slice());
    Read {
        tree,
        styles,
        access,
    }
}

impl Read {
    /// Lays it out 200 px wide, and cuts it into pieces 100 px tall.
    fn pages(&self) -> (Page, Vec<Fragment>) {
        let mut fonts = Fonts::new();
        fonts.add(FONT).unwrap();
        let size = |_: usize, _: &ImageSource| Ok((20.0, 10.0));
        let text = |_: &str, _: usize, _: Option<usize>| Ok("seven".to_owned());
        let options = LayoutOptions::new(200.0, 100.0)
            .image_size(&size)
            .fields(&text);
        let page = layout(&self.tree, &self.styles, &fonts, &options).unwrap();
        let mut pieces = fragment(&page, 100.0, |_, _| Ok::<_, Error>(())).unwrap();
        for (i, piece) in pieces.iter_mut().enumerate() {
            let fixed = layout_fixed(&self.tree, &self.styles, &fonts, &options, &page, i);
            piece.children.extend(fixed.unwrap());
        }
        (page, pieces)
    }

    fn places(&self) -> Vec<Places> {
        let (page, pieces) = self.pages();
        pieces
            .iter()
            .map(|root| Places::new(&self.access, &page.styles, root))
            .collect()
    }

    /// The tree as text: `(role child child)`, with texts in quotes.
    fn outline(&self) -> String {
        let mut out = String::new();
        for step in self.access.walk() {
            match step {
                Step::Enter(id) => {
                    let node = self.access.get(id).unwrap();
                    if !out.is_empty() && !out.ends_with('(') {
                        out.push(' ');
                    }
                    match (&node.text, node.role) {
                        (Some(text), _) => out.push_str(&format!("{text:?}")),
                        (_, Role::Heading(n)) => out.push_str(&format!("(h{n}")),
                        (_, role) => {
                            let name = role.name().map_or(format!("{role:?}"), str::to_owned);
                            out.push_str(&format!("({name}"));
                        }
                    }
                }
                Step::Leave(id) => {
                    if self.access.get(id).unwrap().text.is_none() {
                        out.push(')');
                    }
                }
            }
        }
        out
    }

    /// The first node of a role.
    fn first(&self, role: Role) -> AccessId {
        let found = self.access.nodes().find(|(_, n)| n.role == role);
        found.unwrap_or_else(|| panic!("no {role:?}")).0
    }
}

#[test]
fn headings_paragraphs_and_landmarks() {
    let r = read(
        r##"{"type": "div", "children": [
        {"type": "header", "children": [{"type": "nav", "children": [
            {"type": "h2", "children": [{"type": "#text", "text": "Menu"}]}]}]},
        {"type": "main", "children": [{"type": "article", "children": [
            {"type": "header", "children": [{"type": "h1", "children": [{"type": "#text", "text": "Title"}]}]},
            {"type": "p", "children": [{"type": "#text", "text": "Some "},
                {"type": "strong", "children": [{"type": "#text", "text": "bold"}]}]},
            {"type": "div", "children": [{"type": "#text", "text": "Loose"},
                {"type": "hr"}, {"type": "#text", "text": "more"}]},
            {"type": "pre", "children": [{"type": "code", "children": [{"type": "#text", "text": "x"}]}]}]}]},
        {"type": "aside", "children": []},
        {"type": "footer", "children": [{"type": "#text", "text": "End"}]}]}"##,
    );
    assert_eq!(
        r.outline(),
        r#"(document (banner (navigation (h2 "Menu"))) "#.to_owned()
            + r#"(main (article (h1 "Title") (paragraph "Some " "bold") "#
            + r#"(Run "Loose") (separator) (Run "more") (paragraph (code "x")))) "#
            + r#"(complementary) (contentinfo (Run "End")))"#
    );
}

#[test]
fn lists_have_markers_and_parts_outside_one_are_plain() {
    let r = read(
        r##"{"type": "div", "children": [
        {"type": "ol", "children": [
            {"type": "li", "children": [{"type": "#text", "text": "One"}]},
            {"type": "div", "children": [{"type": "li", "style": {"listStyleType": "none"},
                "children": [{"type": "#text", "text": "Two"},
                    {"type": "ul", "children": [{"type": "li", "children": []}]}]}]}]},
        {"type": "li", "children": [{"type": "#text", "text": "Stray"}]},
        {"type": "ul", "style": {"display": "inline"}, "children": [
            {"type": "li", "style": {"display": "inline"}, "children": [{"type": "#text", "text": "a"}]}]}]}"##,
    );
    assert_eq!(
        r.outline(),
        r#"(document (list (listitem (Marker) "One") "#.to_owned()
            + r#"(listitem (Run "Two") (list (listitem (Marker))))) (Run "Stray") (Run "a"))"#
    );
    let places = &r.places()[0];
    let marker = r.access.marker(2).unwrap();
    assert_eq!(places.text(marker).map(str::trim), Some("1."));
    let (m, item) = (
        places.bounds(marker).unwrap(),
        places.bounds(r.access.of(2).unwrap()).unwrap(),
    );
    assert!(
        m.x < item.x && m.width > 0.0,
        "beside the item: {m:?} {item:?}"
    );
}

const TABLE: &str = r##"{"type": "table", "children": [
    {"type": "caption", "children": [{"type": "#text", "text": "Sales"}]},
    {"type": "thead", "children": [{"type": "tr", "children": [
        {"type": "th", "colSpan": 2, "children": [{"type": "#text", "text": "Both"}]}]}]},
    {"type": "tbody", "children": [
        {"type": "tr", "children": [
            {"type": "th", "rowSpan": 9, "children": [{"type": "#text", "text": "Side"}]},
            {"type": "td", "children": [{"type": "#text", "text": "1"}]}]},
        {"type": "tr", "children": [
            {"type": "td", "children": [{"type": "#text", "text": "2"}]}]}]},
    {"type": "tfoot", "children": [{"type": "tr", "children": [
        {"type": "th", "scope": "rowgroup", "children": [{"type": "#text", "text": "Sum"}]}]}]}]}"##;

#[test]
fn tables_have_groups_headers_scopes_and_spans() {
    let r = read(TABLE);
    assert_eq!(
        r.outline(),
        r#"(document (table (caption "Sales") (rowgroup (row (columnheader "Both"))) "#.to_owned()
            + r#"(rowgroup (row (rowheader "Side") (cell "1")) (row (cell "2"))) "#
            + r#"(rowgroup (row (rowheader "Sum")))))"#
    );
    let groups: Vec<Role> = r
        .access
        .nodes()
        .map(|(_, n)| n.role)
        .filter(|r| matches!(r, Role::RowGroup(_)))
        .collect();
    let part = Role::RowGroup;
    assert_eq!(
        groups,
        [
            part(RowGroup::Head),
            part(RowGroup::Body),
            part(RowGroup::Foot)
        ]
    );
    // table 0, caption 1, thead 2, tr 3, th 4, tbody 5, tr 6, th 7.
    let cell = |node| {
        let n = r.access.get(r.access.of(node).unwrap()).unwrap();
        (n.scope, n.row_span, n.col_span)
    };
    assert_eq!(cell(4), (Some(HeaderScope::Col), None, Some(2)));
    // As far as its row group goes, not the 9 it asks for.
    assert_eq!(cell(7), (Some(HeaderScope::Row), Some(2), None));
    assert_eq!(cell(8), (None, None, None));
    assert_eq!(cell(13), (Some(HeaderScope::RowGroup), None, None));
    assert_eq!(r.access.name(r.first(Role::Table)), "Sales");
    // The body is on the second piece. A row is where its own cells are, and
    // a table's box has its caption in it.
    let places = r.places();
    let bounds = |page: usize, node| places[page].bounds(r.access.of(node).unwrap()).unwrap();
    assert!(bounds(1, 7).height > bounds(1, 9).height);
    assert_eq!(bounds(1, 6).height, bounds(1, 7).height);
    let (table, caption) = (bounds(0, 0), bounds(0, 1));
    assert_eq!((table.y, caption.y), (0.0, 0.0));
    assert!(table.height > caption.height);
}

#[test]
fn images_are_named_or_left_out() {
    let r = read(
        r##"{"type": "div", "children": [
        {"type": "img", "src": "a", "alt": "A star"},
        {"type": "img", "src": "a"},
        {"type": "img", "src": "a", "alt": ""},
        {"type": "svg", "viewBox": "0 0 1 1"},
        {"type": "svg", "viewBox": "0 0 1 1", "alt": "A dot"},
        {"type": "svg", "viewBox": "0 0 1 1", "aria-label": "Close"},
        {"type": "svg", "viewBox": "0 0 1 1", "aria-hidden": "true"},
        {"type": "img", "src": "a", "alt": "Old", "aria-label": "New"},
        {"type": "img", "src": "a", "alt": "Frame", "role": "presentation"},
        {"type": "figure", "children": [{"type": "img", "src": "a", "alt": "Bars"},
            {"type": "figcaption", "children": [{"type": "#text", "text": "Growth"}]}]}]}"##,
    );
    let names: Vec<_> = r
        .access
        .nodes()
        .filter(|(_, n)| n.role == Role::Image)
        .map(|(id, _)| r.access.name(id).into_owned())
        .collect();
    assert_eq!(names, ["A star", "", "A dot", "Close", "New", "Bars"]);
    // The drawing nothing describes: not the hidden one.
    assert_eq!(r.access.undescribed(), [4]);
    assert_eq!(r.access.name(r.first(Role::Figure)), "Growth");
}

#[test]
fn links_languages_and_what_stands_between_words() {
    let r = read(
        r##"{"type": "p", "lang": "en", "children": [
        {"type": "#text", "text": "See "},
        {"type": "a", "href": "https://example.org", "children": [{"type": "#text", "text": "the  site"}]},
        {"type": "a", "children": [{"type": "#text", "text": " or"}]},
        {"type": "em", "lang": "fr", "children": [{"type": "#text", "text": "ici"}]},
        {"type": "em", "lang": "en", "children": [{"type": "#text", "text": "x"}]},
        {"type": "svg", "viewBox": "0 0 1 1"},
        {"type": "#text", "text": "y"},
        {"type": "span", "style": {"display": "inline-block"}, "children": [{"type": "#text", "text": "z"}]}]}"##,
    );
    assert_eq!(
        r.outline(),
        r#"(document (paragraph "See " (link "the  site") " or" (generic "ici") "x" "y" (generic (Run "z"))))"#
    );
    let node = |id| r.access.get(id).unwrap();
    let link = node(r.first(Role::Link));
    assert_eq!(link.href, Some(Href::parse("https://example.org").unwrap()));
    assert_eq!(r.access.name(r.first(Role::Link)), "the site");
    // Only where it changes: the document's, then the French.
    let langs: Vec<_> = r
        .access
        .nodes()
        .filter_map(|(_, n)| n.lang.as_deref())
        .collect();
    assert_eq!(langs, ["en", "fr"]);
    let apart: Vec<_> = r.access.nodes().filter(|(_, n)| n.apart).collect();
    assert_eq!(apart.len(), 1, "after the drawing");
    assert_eq!(apart[0].1.text.as_deref(), Some("y"));
    let boxes: Vec<_> = r.access.nodes().filter(|(_, n)| !n.inline).collect();
    assert_eq!(boxes.len(), 4, "document, paragraph, box in the line, run");
}

#[test]
fn reading_order_is_the_trees_whatever_is_painted_first() {
    let r = read(
        r##"{"type": "div", "style": {"position": "relative", "height": 50}, "children": [
        {"type": "p", "style": {"position": "absolute", "top": 30, "margin": 0, "zIndex": 5},
         "children": [{"type": "#text", "text": "First"}]},
        {"type": "p", "style": {"position": "absolute", "top": 0, "margin": 0, "zIndex": -1},
         "children": [{"type": "#text", "text": "Second"}]}]}"##,
    );
    assert_eq!(
        r.outline(),
        r#"(document (paragraph "First") (paragraph "Second"))"#
    );
    let places = &r.places()[0];
    let top = |node| places.bounds(r.access.of(node).unwrap()).unwrap().y;
    assert_eq!((top(1), top(2)), (30.0, 0.0));
}

#[test]
fn roles_and_states_come_from_the_attributes() {
    let r = read(
        r##"{"type": "div", "children": [
        {"type": "div", "role": "checkbox", "aria-checked": "mixed", "aria-disabled": true,
         "children": [{"type": "#text", "text": "All"}]},
        {"type": "span", "role": "button", "aria-pressed": "true", "aria-expanded": "false",
         "aria-description": "Opens a menu", "aria-label": "More", "children": [{"type": "#text", "text": "…"}]},
        {"type": "a", "href": "#x", "aria-current": "page", "id": "x", "aria-label": "  ",
         "children": [{"type": "#text", "text": "Home"}]},
        {"type": "h3", "role": "heading", "children": []},
        {"type": "div", "role": "heading", "children": []},
        {"type": "ul", "role": "none", "children": [{"type": "li", "children": [{"type": "#text", "text": "a"}]}]},
        {"type": "div", "aria-selected": "true", "children": []},
        {"type": "section", "aria-hidden": "true", "children": [{"type": "h1", "children": []}]},
        {"type": "section", "aria-hidden": "false", "aria-label": "News", "children": []}]}"##,
    );
    assert_eq!(
        r.outline(),
        r#"(document (checkbox "All") (Run (button "…") (link "Home")) (h3) (h2) (Run "a") (generic) (region))"#
    );
    let aria = |node| &r.access.get(r.access.of(node).unwrap()).unwrap().aria;
    assert_eq!(
        (aria(1).checked, aria(1).disabled),
        (Some(Toggle::Mixed), Some(true))
    );
    assert_eq!(
        (aria(2).pressed, aria(2).expanded),
        (Some(Toggle::On), Some(false))
    );
    assert_eq!(aria(2).description.as_deref(), Some("Opens a menu"));
    assert_eq!(aria(3).current, Some(Current::Page));
    let name = |role| r.access.name(r.first(role)).into_owned();
    assert_eq!(name(Role::Button), "More");
    assert_eq!(name(Role::Checkbox), "All");
    // A blank label is none.
    assert_eq!(name(Role::Link), "Home");
    assert_eq!(name(Role::Region), "News");
}

#[test]
fn names_set_boxes_apart_and_use_the_names_inside() {
    let r = read(
        r##"{"type": "div", "role": "button", "children": [
        {"type": "div", "children": [{"type": "#text", "text": " Save \n as"}]},
        {"type": "div", "children": [{"type": "#text", "text": "P"},
            {"type": "b", "children": [{"type": "#text", "text": "DF"}]},
            {"type": "img", "src": "a", "alt": "lock"},
            {"type": "span", "aria-label": "beta", "children": [{"type": "#text", "text": "β"}]}]}]}"##,
    );
    assert_eq!(
        r.access.name(r.first(Role::Button)),
        "Save as PDF lock beta"
    );
    assert_eq!(
        r.access.name(r.access.root()),
        "",
        "a document is not its text"
    );
}

#[test]
fn text_is_as_laid_out_with_fields_filled_in() {
    let r = read(
        r##"{"type": "p", "style": {"textTransform": "uppercase", "margin": 0}, "children": [
        {"type": "#text", "text": "the   first words of a text that takes more than one line, "},
        {"type": "b", "children": [{"type": "Page"}]}]}"##,
    );
    let places = &r.places()[0];
    let texts: Vec<_> = r
        .access
        .nodes()
        .filter_map(|(id, _)| places.text(id))
        .collect();
    assert_eq!(
        texts,
        [
            "THE FIRST WORDS OF A TEXT THAT TAKES MORE THAN ONE LINE, ",
            "SEVEN"
        ]
    );
    // From where its first line starts to where its last ends.
    let text = places.bounds(r.access.of_text(0).unwrap()).unwrap();
    let p = places.bounds(r.access.of(0).unwrap()).unwrap();
    assert!(text.x == 0.0 && text.height > p.height / 2.0 && text.width <= 200.0);
}

#[test]
fn inline_nodes_are_where_their_text_is() {
    let r = read(
        r##"{"type": "p", "style": {"margin": 0}, "children": [{"type": "#text", "text": "go "},
        {"type": "code", "children": [{"type": "#text", "text": "there"}]},
        {"type": "a", "href": "https://example.org", "style": {"padding": 4},
         "children": [{"type": "#text", "text": "now"}]}]}"##,
    );
    let places = &r.places()[0];
    let at = |id| places.bounds(id).unwrap();
    assert_eq!(at(r.first(Role::Code)), at(r.access.of_text(1).unwrap()));
    let (link, text) = (at(r.first(Role::Link)), at(r.access.of_text(2).unwrap()));
    assert!(
        (link.width - text.width - 8.0).abs() < 0.01,
        "with its padding"
    );
}

#[test]
fn transforms_move_bounds() {
    let r = read(
        r##"{"type": "div", "role": "img", "style": {"width": 40, "height": 20,
        "rotate": "90deg"}}"##,
    );
    let b = r.places()[0].bounds(r.first(Role::Image)).unwrap();
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    assert!(near(b.x, 10.0) && near(b.y, -10.0), "{b:?}");
    assert!(near(b.width, 20.0) && near(b.height, 40.0), "{b:?}");
}

#[test]
fn each_piece_has_its_own_part_and_copies_have_none() {
    let r = read(
        r##"{"type": "div", "children": [
        {"type": "div", "role": "note", "style": {"position": "fixed", "top": 0, "height": 5}},
        {"type": "table", "children": [
            {"type": "thead", "children": [{"type": "tr", "children": [
                {"type": "th", "children": [{"type": "#text", "text": "Head"}]}]}]},
            {"type": "tbody", "children": [
                {"type": "tr", "style": {"height": 60}, "children": [
                    {"type": "td", "children": [{"type": "#text", "text": "One"}]}]},
                {"type": "tr", "style": {"height": 60}, "children": [
                    {"type": "td", "children": [{"type": "#text", "text": "Two"}]}]}]}]}]}"##,
    );
    let places = r.places();
    assert_eq!(places.len(), 2);
    let on = |id: AccessId| {
        (
            places[0].bounds(id).is_some(),
            places[1].bounds(id).is_some(),
        )
    };
    let text = |n| r.access.of_text(n).unwrap();
    assert_eq!(on(r.first(Role::Note)), (true, false), "fixed");
    assert_eq!(on(text(0)), (true, false), "the header repeats");
    assert_eq!(places[1].text(text(0)), None);
    assert_eq!((on(text(1)), on(text(2))), ((true, false), (false, true)));
    assert_eq!(on(r.first(Role::Table)), (true, true));
}
