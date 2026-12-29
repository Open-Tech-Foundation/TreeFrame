//! A JSON Schema (draft 2020-12) for the input tree, built from the same
//! tables the reader uses: [`Tag::ALL`] and the SVG shapes. A test reads
//! every property it declares back through [`Tree::from_json`], so the
//! schema accepts nothing the reader refuses for its shape.
//!
//! The schema checks shape: node types, property names and value types.
//! The reader also checks what a schema cannot say well, such as whether a
//! `lang` is a BCP 47 tag or an `href` a URL TreeFrame links to, and the
//! [`Limits`](crate::Limits).
//!
//! [`Tree::from_json`]: crate::Tree::from_json

use std::fmt::Write as _;

use crate::{Fields, Tag};

/// A JSON value to write.
enum J {
    Obj(Vec<(&'static str, J)>),
    Arr(Vec<J>),
    Str(String),
    Bool(bool),
    Int(i64),
}

fn s(text: impl Into<String>) -> J {
    J::Str(text.into())
}

fn obj(entries: Vec<(&'static str, J)>) -> J {
    J::Obj(entries)
}

fn r#ref(name: &str) -> J {
    obj(vec![("$ref", s(format!("#/$defs/{name}")))])
}

fn strings<'a>(items: impl IntoIterator<Item = &'a str>) -> J {
    J::Arr(items.into_iter().map(s).collect())
}

fn write(out: &mut String, value: &J, indent: usize) {
    let pad = |out: &mut String, n: usize| out.extend(std::iter::repeat_n(' ', n));
    match value {
        J::Obj(entries) if entries.is_empty() => out.push_str("{}"),
        J::Obj(entries) => {
            out.push_str("{\n");
            for (i, (key, v)) in entries.iter().enumerate() {
                pad(out, indent + 2);
                string(out, key);
                out.push_str(": ");
                write(out, v, indent + 2);
                if i + 1 < entries.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            pad(out, indent);
            out.push('}');
        }
        J::Arr(items) if items.iter().all(|i| matches!(i, J::Str(_))) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write(out, item, indent);
            }
            out.push(']');
        }
        J::Arr(items) => {
            out.push_str("[\n");
            for (i, item) in items.iter().enumerate() {
                pad(out, indent + 2);
                write(out, item, indent + 2);
                if i + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            pad(out, indent);
            out.push(']');
        }
        J::Str(text) => string(out, text),
        J::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        J::Int(n) => {
            let _ = write!(out, "{n}");
        }
    }
}

fn string(out: &mut String, text: &str) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// The SVG elements an `svg` may hold, `g` last.
pub const SHAPE_NAMES: &[&str] = &[
    "path", "rect", "circle", "ellipse", "line", "polyline", "polygon", "g",
];

/// The SVG shapes, with their own attributes: (name, required, optional).
pub(crate) const SHAPES: &[(&str, &[&str], &[&str])] = &[
    ("path", &["d"], &[]),
    ("rect", &["width", "height"], &["x", "y", "rx", "ry"]),
    ("circle", &["r"], &["cx", "cy"]),
    ("ellipse", &["rx", "ry"], &["cx", "cy"]),
    ("line", &[], &["x1", "y1", "x2", "y2"]),
    ("polyline", &["points"], &[]),
    ("polygon", &["points"], &[]),
];

/// Paint attributes, as JSX and as SVG files write them.
const PAINT: &[(&str, &str)] = &[
    ("fill", "paintValue"),
    ("stroke", "paintValue"),
    ("strokeWidth", "number"),
    ("stroke-width", "number"),
    ("strokeLinecap", "lineCap"),
    ("stroke-linecap", "lineCap"),
    ("strokeLinejoin", "lineJoin"),
    ("stroke-linejoin", "lineJoin"),
];

/// What every container, `img` and `svg` takes.
const PROPS: &[(&str, &str)] = &[
    ("className", "className"),
    ("id", "id"),
    ("dir", "dir"),
    ("lang", "lang"),
    ("role", "role"),
    ("aria-label", "words"),
    ("aria-description", "words"),
    ("aria-hidden", "flag"),
    ("aria-disabled", "flag"),
    ("aria-checked", "toggle"),
    ("aria-expanded", "flag"),
    ("aria-selected", "flag"),
    ("aria-pressed", "toggle"),
    ("aria-current", "current"),
    ("style", "style"),
];

/// These words, where `true` and `false` may be booleans.
fn states(words: &[&str]) -> J {
    let words = words.iter().map(|w| s(*w));
    let flags = [J::Bool(true), J::Bool(false)];
    obj(vec![("enum", J::Arr(words.chain(flags).collect()))])
}

fn node_type(name: &str) -> J {
    obj(vec![("const", s(name))])
}

fn object(
    description: &str,
    type_schema: J,
    required: &[&str],
    properties: Vec<(&'static str, J)>,
) -> J {
    let mut props = vec![("type", type_schema)];
    props.extend(properties);
    let mut required_all = vec!["type"];
    required_all.extend_from_slice(required);
    obj(vec![
        ("description", s(description)),
        ("type", s("object")),
        ("required", strings(required_all)),
        ("properties", J::Obj(props)),
        ("additionalProperties", J::Bool(false)),
    ])
}

fn with_props(mut extra: Vec<(&'static str, J)>) -> Vec<(&'static str, J)> {
    let mut props: Vec<(&'static str, J)> = PROPS.iter().map(|(k, d)| (*k, r#ref(d))).collect();
    props.append(&mut extra);
    props
}

fn paint_props() -> Vec<(&'static str, J)> {
    PAINT.iter().map(|(k, d)| (*k, r#ref(d))).collect()
}

/// The schema, as pretty-printed JSON, of trees that may hold these fields.
pub fn json_schema(fields: &Fields) -> String {
    let fields = fields.usable();
    let tags = |pick: fn(Tag) -> bool| -> J {
        obj(vec![(
            "enum",
            strings(Tag::ALL.iter().copied().filter(|t| pick(*t)).map(Tag::name)),
        )])
    };
    let mut defs: Vec<(&'static str, J)> = vec![
        (
            "node",
            obj(vec![(
                "oneOf",
                J::Arr(
                    [
                        "text", "field", "image", "svg", "element", "link", "cell", "header",
                    ]
                    .into_iter()
                    .filter(|name| *name != "field" || !fields.is_empty())
                    .map(r#ref)
                    .collect(),
                ),
            )]),
        ),
        (
            "text",
            object(
                "Text. Runs of white space collapse as CSS's `white-space: normal` unless a class says otherwise.",
                node_type("#text"),
                &["text"],
                vec![("text", obj(vec![("type", s("string"))]))],
            ),
        ),
        (
            "image",
            object(
                "An image: `src` is a key the caller registered with its bytes.",
                node_type("img"),
                &["src"],
                with_props(vec![
                    ("src", obj(vec![("type", s("string"))])),
                    ("alt", r#ref("alt")),
                ]),
            ),
        ),
        ("svg", {
            let mut props = with_props(vec![
                (
                    "viewBox",
                    obj(vec![
                        ("type", s("string")),
                        (
                            "description",
                            s("Four numbers: min-x, min-y, width, height."),
                        ),
                    ]),
                ),
                ("alt", r#ref("alt")),
                ("width", r#ref("number")),
                ("height", r#ref("number")),
                (
                    "xmlns",
                    obj(vec![("const", s("http://www.w3.org/2000/svg"))]),
                ),
                ("children", r#ref("shapes")),
            ]);
            props.extend(paint_props());
            object("Inline SVG.", node_type("svg"), &[], props)
        }),
        (
            "element",
            object(
                "A container; its tag picks default styles only.",
                tags(|t| t != Tag::A && !t.has_col_span()),
                &[],
                with_props(vec![("children", r#ref("children"))]),
            ),
        ),
        (
            "link",
            object(
                "A link: `https://`, `mailto:`, `tel:` or `#id` of an element in the tree.",
                tags(|t| t == Tag::A),
                &[],
                with_props(vec![
                    ("href", obj(vec![("type", s("string"))])),
                    ("children", r#ref("children")),
                ]),
            ),
        ),
        (
            "cell",
            object(
                "A table cell.",
                tags(|t| t == Tag::Td),
                &[],
                with_props(vec![
                    ("colSpan", r#ref("span")),
                    ("colspan", r#ref("span")),
                    ("rowSpan", r#ref("rowSpan")),
                    ("rowspan", r#ref("rowSpan")),
                    ("children", r#ref("children")),
                ]),
            ),
        ),
        (
            "header",
            object(
                "A table header cell.",
                tags(|t| t == Tag::Th),
                &[],
                with_props(vec![
                    ("colSpan", r#ref("span")),
                    ("colspan", r#ref("span")),
                    ("rowSpan", r#ref("rowSpan")),
                    ("rowspan", r#ref("rowSpan")),
                    (
                        "scope",
                        obj(vec![
                            (
                                "enum",
                                J::Arr(crate::HeaderScope::NAMES.into_iter().map(s).collect()),
                            ),
                            ("description", s("Which cells it is the header of.")),
                        ]),
                    ),
                    ("children", r#ref("children")),
                ]),
            ),
        ),
        (
            "children",
            obj(vec![("type", s("array")), ("items", r#ref("node"))]),
        ),
        (
            "shapes",
            obj(vec![("type", s("array")), ("items", r#ref("shape"))]),
        ),
        ("shape", {
            let mut refs: Vec<J> = SHAPES.iter().map(|(name, ..)| r#ref(name)).collect();
            refs.push(r#ref("g"));
            obj(vec![("oneOf", J::Arr(refs))])
        }),
        ("g", {
            let mut props = paint_props();
            props.push(("children", r#ref("shapes")));
            object(
                "A group of shapes, sharing paint.",
                node_type("g"),
                &[],
                props,
            )
        }),
        (
            "className",
            obj(vec![
                ("type", s("string")),
                (
                    "description",
                    s("Tailwind classes, separated by spaces: see docs/SUPPORTED.md."),
                ),
            ]),
        ),
        ("id", obj(vec![("type", s("string"))])),
        ("dir", obj(vec![("enum", strings(["ltr", "rtl", "auto"]))])),
        (
            "lang",
            obj(vec![
                ("type", s("string")),
                (
                    "description",
                    s("A BCP 47 language tag, such as `en` or `pt-BR`."),
                ),
                ("pattern", s("^[A-Za-z]{1,8}(-[A-Za-z0-9]{1,8})*$")),
            ]),
        ),
        (
            "role",
            obj(vec![
                ("enum", strings(crate::Role::names())),
                (
                    "description",
                    s("What it is to assistive technology, if not what its tag says."),
                ),
            ]),
        ),
        (
            "words",
            obj(vec![
                ("type", s("string")),
                ("description", s("For assistive technology; never drawn.")),
            ]),
        ),
        ("flag", states(&["true", "false"])),
        ("toggle", states(&["true", "false", "mixed"])),
        ("current", states(&crate::aria::CURRENT)),
        (
            "style",
            obj(vec![
                (
                    "description",
                    s(
                        "CSS properties in camelCase (`paddingLeft`); bare numbers are px where CSS takes lengths: see docs/SUPPORTED.md.",
                    ),
                ),
                ("type", s("object")),
                (
                    "additionalProperties",
                    obj(vec![("type", strings(["number", "string"]))]),
                ),
            ]),
        ),
        (
            "number",
            obj(vec![(
                "oneOf",
                J::Arr(vec![
                    obj(vec![("type", s("number"))]),
                    obj(vec![
                        ("type", s("string")),
                        (
                            "pattern",
                            s(r"^\s*[-+]?([0-9]+\.?[0-9]*|\.[0-9]+)([eE][-+]?[0-9]+)?\s*$"),
                        ),
                    ]),
                ]),
            )]),
        ),
        (
            "span",
            obj(vec![
                ("type", s("integer")),
                ("minimum", J::Int(1)),
                ("maximum", J::Int(1000)),
            ]),
        ),
        (
            "rowSpan",
            obj(vec![
                ("type", s("integer")),
                ("description", s("0 is to the end of the row group.")),
                ("minimum", J::Int(0)),
                ("maximum", J::Int(65534)),
            ]),
        ),
        (
            "alt",
            obj(vec![
                ("type", s("string")),
                (
                    "description",
                    s("What it shows, in words; empty for decoration."),
                ),
            ]),
        ),
        (
            "paintValue",
            obj(vec![
                ("type", s("string")),
                ("description", s("A CSS colour, `none` or `currentColor`.")),
            ]),
        ),
        (
            "lineCap",
            obj(vec![("enum", strings(["butt", "round", "square"]))]),
        ),
        (
            "lineJoin",
            obj(vec![("enum", strings(["miter", "round", "bevel"]))]),
        ),
    ];
    for (name, required, optional) in SHAPES {
        let mut props: Vec<(&'static str, J)> = required
            .iter()
            .chain(optional.iter())
            .map(|k| {
                let schema = if matches!(*k, "d" | "points") {
                    obj(vec![("type", s("string"))])
                } else {
                    r#ref("number")
                };
                (*k, schema)
            })
            .collect();
        props.extend(paint_props());
        defs.push((
            name,
            object(
                &format!("SVG `<{name}>`."),
                node_type(name),
                required,
                props,
            ),
        ));
    }
    if !fields.is_empty() {
        defs.push((
            "field",
            object(
                "Text the program that renders the tree fills in.",
                obj(vec![("enum", strings(fields))]),
                &[],
                vec![],
            ),
        ));
    }
    let schema = obj(vec![
        ("$schema", s("https://json-schema.org/draft/2020-12/schema")),
        (
            "$id",
            s("https://github.com/Open-Tech-Foundation/TreeFrame/blob/main/docs/tree.schema.json"),
        ),
        ("title", s("TreeFrame input tree")),
        (
            "description",
            s(
                "The tree otf-treeframe renders: what JSX compiles to, as JSON. Generated from otf-treeframe-nodes's tables.",
            ),
        ),
        ("$ref", s("#/$defs/node")),
        ("$defs", J::Obj(defs)),
    ]);
    let mut out = String::new();
    write(&mut out, &schema, 0);
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::{Value, parse};
    use crate::{Limits, Tree};

    fn names() -> Fields {
        Fields::new(["Clock", "div"])
    }

    fn read(json: &str) -> Result<Tree, crate::Error> {
        Tree::from_json_with(json.as_bytes(), &Limits::new(), &names())
    }

    fn schema() -> Value {
        parse(json_schema(&names()).as_bytes(), &Limits::new()).unwrap_or(Value::Null)
    }

    fn get<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
        match value {
            Value::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn def<'a>(schema: &'a Value, name: &str) -> &'a Value {
        get(schema, "$defs")
            .and_then(|d| get(d, name))
            .unwrap_or(&Value::Null)
    }

    fn keys(value: Option<&Value>) -> Vec<String> {
        match value {
            Some(Value::Object(entries)) => entries.iter().map(|(k, _)| k.clone()).collect(),
            _ => Vec::new(),
        }
    }

    fn sample(property: &str) -> &'static str {
        match property {
            "className" => r#""p-4""#,
            "id" => r#""a""#,
            "dir" => r#""rtl""#,
            "lang" => r#""en""#,
            "style" => r#"{"paddingLeft": 4}"#,
            "children" => "[]",
            "href" => r#""https://example.org/""#,
            "colSpan" | "colspan" | "rowSpan" | "rowspan" => "2",
            "src" => r#""logo""#,
            "alt" => r#""A chart""#,
            "scope" => r#""row""#,
            "role" => r#""button""#,
            "aria-label" | "aria-description" => r#""Close""#,
            "aria-checked" | "aria-pressed" => r#""mixed""#,
            "aria-current" => r#""page""#,
            _ if property.starts_with("aria-") => "true",
            "viewBox" => r#""0 0 24 24""#,
            "xmlns" => r#""http://www.w3.org/2000/svg""#,
            "fill" | "stroke" => r#""none""#,
            "strokeLinecap" | "stroke-linecap" => r#""round""#,
            "strokeLinejoin" | "stroke-linejoin" => r#""bevel""#,
            "d" => r#""M0 0L1 1""#,
            "points" => r#""0 0 1 1""#,
            "text" => r#""hi""#,
            _ => r#""24""#,
        }
    }

    /// The node as JSON, with its required properties and `extra`.
    fn node(def: &Value, extra: &str) -> String {
        let ty = get(def, "properties").and_then(|p| get(p, "type"));
        let name = match ty.and_then(|t| get(t, "const")).or_else(|| {
            match ty.and_then(|t| get(t, "enum")) {
                Some(Value::Array(names)) => names.first(),
                _ => None,
            }
        }) {
            Some(Value::String(name)) => name.clone(),
            _ => String::new(),
        };
        let mut fields = vec![format!(r#""type": "{name}""#)];
        if let Some(Value::Array(required)) = get(def, "required") {
            for r in required {
                if let Value::String(r) = r
                    && r != "type"
                {
                    fields.push(format!(r#""{r}": {}"#, sample(r)));
                }
            }
        }
        if !extra.is_empty() {
            fields.push(extra.to_owned());
        }
        format!("{{{}}}", fields.join(", "))
    }

    /// Where a definition's nodes can stand: shapes go in an `svg`.
    fn wrap(name: &str, json: &str) -> String {
        if SHAPES.iter().any(|(n, ..)| *n == name) || name == "g" {
            format!(r#"{{"type": "svg", "children": [{json}]}}"#)
        } else {
            json.to_owned()
        }
    }

    #[test]
    fn every_declared_property_is_read_and_others_refused() {
        let schema = schema();
        let mut names: Vec<&str> = vec![
            "text", "field", "image", "svg", "element", "link", "cell", "g",
        ];
        names.extend(SHAPES.iter().map(|(n, ..)| *n));
        for name in names {
            let def = def(&schema, name);
            let properties = keys(get(def, "properties"));
            assert!(properties.contains(&"type".to_owned()), "{name}");
            let bare = node(def, "");
            assert!(read(&wrap(name, &bare)).is_ok(), "{name}: {bare}");
            for property in properties.iter().filter(|p| *p != "type") {
                if let Some(Value::Array(required)) = get(def, "required")
                    && required
                        .iter()
                        .any(|r| matches!(r, Value::String(r) if r == property))
                {
                    continue;
                }
                let json = node(def, &format!(r#""{property}": {}"#, sample(property)));
                if let Err(e) = read(&wrap(name, &json)) {
                    panic!("{name}.{property}: {json}: {e}");
                }
            }
            let json = node(def, r#""bogus": 1"#);
            assert!(
                read(&wrap(name, &json)).is_err(),
                "{name} takes any property"
            );
        }
    }

    #[test]
    fn every_tag_is_in_one_definition() {
        let schema = schema();
        let mut listed = Vec::new();
        for name in ["element", "link", "cell", "header"] {
            let ty = get(def(&schema, name), "properties").and_then(|p| get(p, "type"));
            if let Some(Value::Array(tags)) = ty.and_then(|t| get(t, "enum")) {
                for t in tags {
                    if let Value::String(t) = t {
                        listed.push(t.clone());
                    }
                }
            }
        }
        let mut all: Vec<String> = Tag::ALL.iter().map(|t| t.name().to_owned()).collect();
        all.sort();
        listed.sort();
        assert_eq!(listed, all);
        for (name, ..) in SHAPES {
            assert!(crate::ShapeKind::is_name(name), "{name}");
            assert!(SHAPE_NAMES.contains(name), "{name}");
        }
        assert_eq!(SHAPE_NAMES.len(), SHAPES.len() + 1);
        assert!(SHAPE_NAMES.iter().all(|n| crate::ShapeKind::is_name(n)));
    }

    #[test]
    fn schema_is_stable() {
        assert_eq!(json_schema(&names()), json_schema(&names()));
        assert!(json_schema(&names()).ends_with("}\n"));
    }

    #[test]
    fn fields_are_in_it_when_there_are_any() {
        let with = schema();
        let ty = get(def(&with, "field"), "properties").and_then(|p| get(p, "type"));
        let Some(Value::Array(listed)) = ty.and_then(|t| get(t, "enum")) else {
            panic!("no names")
        };
        assert!(matches!(&listed[..], [Value::String(n)] if n == "Clock"));
        assert!(!json_schema(&Fields::default()).contains("field"));
    }
}
