// The screen `tsr bench:frame` draws: an orders page of an admin interface,
// with a side bar, a tool bar, four figures and a table of 40 rows.
const text = (text) => ({ type: "#text", text });
const box = (type, className, ...children) => ({
  type,
  className,
  children: children.map((c) => (typeof c === "string" ? text(c) : c)),
});

const nav = ["Overview", "Orders", "Customers", "Products", "Invoices", "Reports", "Discounts", "Team", "Settings"];
const names = ["Amara Okafor", "Jonas Lindqvist", "Mei Tanaka", "Sofia Marino", "Ravi Menon", "Lucía Ortega", "Tomasz Nowak", "Hannah Weiss"];
const states = [
  ["Paid", "bg-green-100 text-green-800"],
  ["Pending", "bg-amber-100 text-amber-800"],
  ["Refunded", "bg-slate-200 text-slate-700"],
];

const figure = (label, value, note) =>
  box("div", "flex-1 rounded-lg border border-slate-200 bg-white p-4 shadow-sm",
    box("p", "text-xs text-slate-500", label),
    box("p", "mt-1 text-2xl font-bold text-slate-900", value),
    box("p", "mt-1 text-xs text-green-700", note));

const row = (i) => {
  const [state, colours] = states[i % 5 === 1 ? 1 : i % 7 === 3 ? 2 : 0];
  return box("tr", i % 2 ? "bg-slate-50" : "bg-white",
    box("td", "px-3 py-1 font-medium text-indigo-700", `#${10480 - i}`),
    box("td", "px-3 py-1", names[i % names.length]),
    box("td", "px-3 py-1 text-slate-500", `${1 + (i % 28)} March 2026`),
    box("td", "px-3 py-1", { ...box("span", `rounded-full px-2 text-xs ${colours}`, state), ...(i === 12 ? { id: "state" } : {}) }),
    box("td", "px-3 py-1 text-right", `${(((i * 7919) % 90000) / 100 + 12).toFixed(2)} EUR`));
};

export const screen = box("div", "flex h-full bg-slate-100 text-sm text-slate-800",
  box("nav", "flex w-52 flex-col gap-1 bg-slate-900 p-4 text-slate-300",
    box("p", "mb-4 text-lg font-bold text-white", "Storefront"),
    ...nav.map((n) => ({ ...box("div", `rounded-md px-3 py-2 ${n === "Orders" ? "bg-slate-700 text-white" : ""}`, n), role: "link" }))),
  box("main", "flex flex-1 flex-col gap-4 p-6",
    box("div", "flex items-center justify-between",
      box("h1", "text-xl font-bold", "Orders"),
      box("div", "flex gap-2",
        { ...box("div", "rounded-md border border-slate-300 bg-white px-3 py-1", "Export"), role: "button" },
        { ...box("div", "rounded-md bg-indigo-600 px-3 py-1 text-white", "New order"), role: "button" })),
    box("div", "flex gap-4",
      figure("Revenue", "48,210 EUR", "+12% this month"),
      figure("Orders", "1,284", "+4% this month"),
      figure("Average order", "37.55 EUR", "+7% this month"),
      figure("Refunds", "18", "-3% this month")),
    box("table", "w-full border border-slate-200",
      box("thead", "bg-slate-200 text-left text-xs",
        box("tr", "", ...["Order", "Customer", "Date", "State", "Total"].map((h) => box("th", "px-3 py-2", h)))),
      box("tbody", "", ...Array.from({ length: 40 }, (_, i) => row(i))))));
