// The templates, once each, for every library: boxes and text with `style`
// objects, using only what all of them lay out (flex rows and columns).

const box = (style, ...children) => ({ style, children });
const text = (style, value) => ({ style, text: value });

function card() {
  return box(
    { display: "flex", flexDirection: "column", justifyContent: "space-between", boxSizing: "border-box", width: 1200, height: 630, padding: 64, backgroundColor: "#4f46e5", color: "#ffffff" },
    text({ fontSize: 28 }, "opentechf.org"),
    box(
      { display: "flex", flexDirection: "column" },
      text({ fontSize: 72, fontWeight: 700, lineHeight: 1.1 }, "Documents and images from one tree"),
      text({ fontSize: 32, marginTop: 24, color: "#c7d2fe" }, "Laid out like the web, without a browser."),
    ),
    box(
      { display: "flex", flexDirection: "row" },
      ...["PDF", "SVG", "PNG"].map((t) =>
        text({ fontSize: 24, marginRight: 16, paddingTop: 8, paddingBottom: 8, paddingLeft: 20, paddingRight: 20, borderRadius: 20, backgroundColor: "#6366f1" }, t)),
    ),
  );
}

export const templates = {
  card: { name: "Social card, 1200 × 630", tree: card() },
};

/// The tree as TreeFrame's JSON.
export function toTreeFrame(node) {
  const children = "text" in node ? [{ type: "#text", text: node.text }] : node.children.map(toTreeFrame);
  return { type: "div", style: node.style, children };
}

/// The tree as React-like elements of `div`s.
export function toElements(node) {
  const children = "text" in node ? node.text : node.children.map(toElements);
  return { type: "div", key: null, props: { style: node.style, children } };
}
