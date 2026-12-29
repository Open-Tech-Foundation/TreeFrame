//! What a node says of itself to assistive technology: the `role` and
//! `aria-*` attributes TreeFrame reads.

use crate::error::Error;

/// What a node is: WAI-ARIA's roles, and three of a tree's own that no
/// attribute names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Role {
    /// `heading`, at a level from 1 to 6. The attribute alone gives level 2,
    /// as in ARIA, and an `h1`–`h6` keeps its own.
    Heading(u8),
    /// `rowgroup`: a table's head, body or foot.
    RowGroup(RowGroup),
    /// `document`: what the root of an accessibility tree is.
    Document,
    /// A text node.
    Text,
    /// A list item's number or bullet.
    Marker,
    /// Text beside boxes with no element of its own: one paragraph.
    Run,
    /// `none`, or `presentation`: the element means nothing; what it holds
    /// still does.
    Presentation,
    /// `generic`: an element of no other role that has something to say, such
    /// as a language, or a box in a line of text.
    Generic,
    /// `alert`
    Alert,
    /// `alertdialog`
    AlertDialog,
    /// `article`
    Article,
    /// `banner`: a page's header.
    Banner,
    /// `blockquote`
    Blockquote,
    /// `button`
    Button,
    /// `caption`
    Caption,
    /// `cell`
    Cell,
    /// `checkbox`
    Checkbox,
    /// `code`
    Code,
    /// `columnheader`
    ColumnHeader,
    /// `combobox`
    ComboBox,
    /// `complementary`: beside the main content.
    Complementary,
    /// `contentinfo`: a page's footer.
    ContentInfo,
    /// `dialog`
    Dialog,
    /// `figure`: content with a caption.
    Figure,
    /// `form`
    Form,
    /// `group`
    Group,
    /// `img`, or `image`
    Image,
    /// `link`
    Link,
    /// `list`
    List,
    /// `listbox`
    ListBox,
    /// `listitem`
    ListItem,
    /// `log`
    Log,
    /// `main`
    Main,
    /// `menu`
    Menu,
    /// `menubar`
    MenuBar,
    /// `menuitem`
    MenuItem,
    /// `menuitemcheckbox`
    MenuItemCheckbox,
    /// `menuitemradio`
    MenuItemRadio,
    /// `navigation`
    Navigation,
    /// `note`
    Note,
    /// `option`
    Option,
    /// `paragraph`
    Paragraph,
    /// `radio`
    Radio,
    /// `radiogroup`
    RadioGroup,
    /// `region`: a section; one without a label is no landmark.
    Region,
    /// `row`
    Row,
    /// `rowheader`
    RowHeader,
    /// `search`
    Search,
    /// `searchbox`
    SearchBox,
    /// `separator`
    Separator,
    /// `status`
    Status,
    /// `switch`
    Switch,
    /// `tab`
    Tab,
    /// `tablist`
    TabList,
    /// `tabpanel`
    TabPanel,
    /// `table`
    Table,
    /// `textbox`
    TextBox,
    /// `toolbar`
    Toolbar,
    /// `tooltip`
    Tooltip,
    /// `tree`
    Tree,
    /// `treeitem`
    TreeItem,
}

/// Which part of a table a row group is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RowGroup {
    /// `thead`
    Head,
    /// `tbody`, or a `rowgroup` role.
    Body,
    /// `tfoot`
    Foot,
}

/// The roles by the name `role` takes, one name each.
const ROLES: &[(&str, Role)] = &[
    ("alert", Role::Alert),
    ("alertdialog", Role::AlertDialog),
    ("article", Role::Article),
    ("banner", Role::Banner),
    ("blockquote", Role::Blockquote),
    ("button", Role::Button),
    ("caption", Role::Caption),
    ("cell", Role::Cell),
    ("checkbox", Role::Checkbox),
    ("code", Role::Code),
    ("columnheader", Role::ColumnHeader),
    ("combobox", Role::ComboBox),
    ("complementary", Role::Complementary),
    ("contentinfo", Role::ContentInfo),
    ("dialog", Role::Dialog),
    ("document", Role::Document),
    ("figure", Role::Figure),
    ("form", Role::Form),
    ("generic", Role::Generic),
    ("group", Role::Group),
    ("heading", Role::Heading(2)),
    ("img", Role::Image),
    ("link", Role::Link),
    ("list", Role::List),
    ("listbox", Role::ListBox),
    ("listitem", Role::ListItem),
    ("log", Role::Log),
    ("main", Role::Main),
    ("menu", Role::Menu),
    ("menubar", Role::MenuBar),
    ("menuitem", Role::MenuItem),
    ("menuitemcheckbox", Role::MenuItemCheckbox),
    ("menuitemradio", Role::MenuItemRadio),
    ("navigation", Role::Navigation),
    ("none", Role::Presentation),
    ("note", Role::Note),
    ("option", Role::Option),
    ("paragraph", Role::Paragraph),
    ("radio", Role::Radio),
    ("radiogroup", Role::RadioGroup),
    ("region", Role::Region),
    ("row", Role::Row),
    ("rowgroup", Role::RowGroup(RowGroup::Body)),
    ("rowheader", Role::RowHeader),
    ("search", Role::Search),
    ("searchbox", Role::SearchBox),
    ("separator", Role::Separator),
    ("status", Role::Status),
    ("switch", Role::Switch),
    ("tab", Role::Tab),
    ("table", Role::Table),
    ("tablist", Role::TabList),
    ("tabpanel", Role::TabPanel),
    ("textbox", Role::TextBox),
    ("toolbar", Role::Toolbar),
    ("tooltip", Role::Tooltip),
    ("tree", Role::Tree),
    ("treeitem", Role::TreeItem),
];

/// ARIA's second names.
const SYNONYMS: &[(&str, Role)] = &[("image", Role::Image), ("presentation", Role::Presentation)];

const ROLE_HINT: &str = "Use one role TreeFrame reads, such as `button`, `heading` or `region`: \
     docs/SUPPORTED.md lists them. Roles that need a value (`slider`, `progressbar`) are not \
     supported yet.";

impl Role {
    /// Every name `role` takes.
    pub fn names() -> impl Iterator<Item = &'static str> {
        ROLES.iter().chain(SYNONYMS).map(|(name, _)| *name)
    }

    /// Reads a `role`: one name.
    ///
    /// # Errors
    ///
    /// `ERR_TREEFRAME_UNSUPPORTED`, with a hint, for any other text.
    pub fn parse(role: &str) -> Result<Self, Error> {
        ROLES
            .iter()
            .chain(SYNONYMS)
            .find(|(name, _)| *name == role)
            .map(|(_, role)| *role)
            .ok_or_else(|| {
                Error::unsupported(format!("role \"{}\"", role.escape_debug()))
                    .with_subject(role)
                    .with_hint(Some(ROLE_HINT))
            })
    }

    /// Its name in ARIA; `None` for the three that are not ARIA's.
    pub fn name(self) -> Option<&'static str> {
        let same = |role: Self| match (role, self) {
            (Self::Heading(_), Self::Heading(_)) | (Self::RowGroup(_), Self::RowGroup(_)) => true,
            _ => role == self,
        };
        ROLES
            .iter()
            .find(|(_, role)| same(*role))
            .map(|(name, _)| *name)
    }

    /// Whether a node may be given it.
    pub(crate) fn check(self) -> Result<(), Error> {
        match self {
            Self::Heading(level) if !(1..=6).contains(&level) => Err(Error::invalid(format!(
                "a heading's level must be from 1 to 6, not {level}"
            ))),
            _ if self.name().is_none() => Err(Error::invalid(format!(
                "a node cannot be given the role {self:?}"
            ))),
            _ => Ok(()),
        }
    }
}

/// Whether something is on: `aria-checked` and `aria-pressed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Toggle {
    /// `false`
    Off,
    /// `true`
    On,
    /// `mixed`: on for part of what it stands for.
    Mixed,
}

/// Which of several is the current one: `aria-current`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Current {
    /// `true`: of any kind.
    Item,
    /// `page`
    Page,
    /// `step`
    Step,
    /// `location`
    Location,
    /// `date`
    Date,
    /// `time`
    Time,
}

/// A node's `aria-*` attributes. `None` is one not given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Aria {
    /// `aria-label`: its name, in place of its text or `alt`. One that is
    /// empty or blank counts as none.
    pub label: Option<String>,
    /// `aria-description`: more about it, after its name.
    pub description: Option<String>,
    /// `aria-hidden`: it and all it holds are drawn, and are no part of the
    /// accessibility tree.
    pub hidden: Option<bool>,
    /// `aria-disabled`
    pub disabled: Option<bool>,
    /// `aria-checked`
    pub checked: Option<Toggle>,
    /// `aria-expanded`
    pub expanded: Option<bool>,
    /// `aria-selected`
    pub selected: Option<bool>,
    /// `aria-pressed`
    pub pressed: Option<Toggle>,
    /// `aria-current`; `false` is `None`.
    pub current: Option<Current>,
}

impl Aria {
    /// The attributes read, as written.
    pub const NAMES: [&'static str; 9] = [
        "aria-label",
        "aria-description",
        "aria-hidden",
        "aria-disabled",
        "aria-checked",
        "aria-expanded",
        "aria-selected",
        "aria-pressed",
        "aria-current",
    ];

    /// None given.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets one by its name, from its text.
    ///
    /// # Errors
    ///
    /// `ERR_TREEFRAME_INVALID` for a value it does not take, and
    /// `ERR_TREEFRAME_UNSUPPORTED` for a name that is not in
    /// [`NAMES`](Self::NAMES).
    pub fn set(&mut self, name: &str, value: &str) -> Result<(), Error> {
        match name {
            "aria-label" => self.label = Some(value.to_owned()),
            "aria-description" => self.description = Some(value.to_owned()),
            "aria-hidden" => self.hidden = Some(flag(name, value)?),
            "aria-disabled" => self.disabled = Some(flag(name, value)?),
            "aria-checked" => self.checked = Some(toggle(name, value)?),
            "aria-expanded" => self.expanded = Some(flag(name, value)?),
            "aria-selected" => self.selected = Some(flag(name, value)?),
            "aria-pressed" => self.pressed = Some(toggle(name, value)?),
            "aria-current" => self.current = current(name, value)?,
            _ => {
                let hint =
                    crate::gaps::hint(crate::gaps::GAPS, crate::gaps::GapKind::Attribute, name);
                return Err(Error::unsupported(format!("property \"{name}\""))
                    .with_subject(name)
                    .with_hint(hint));
            }
        }
        Ok(())
    }

    /// Takes over what `from` has for one of [`NAMES`](Self::NAMES); whether
    /// it is one.
    pub(crate) fn take(&mut self, name: &str, from: Self) -> bool {
        match name {
            "aria-label" => self.label = from.label,
            "aria-description" => self.description = from.description,
            "aria-hidden" => self.hidden = from.hidden,
            "aria-disabled" => self.disabled = from.disabled,
            "aria-checked" => self.checked = from.checked,
            "aria-expanded" => self.expanded = from.expanded,
            "aria-selected" => self.selected = from.selected,
            "aria-pressed" => self.pressed = from.pressed,
            "aria-current" => self.current = from.current,
            _ => return false,
        }
        true
    }
}

fn wrong(name: &str, takes: &str, value: &str) -> Error {
    Error::invalid(format!(
        "\"{name}\" must be one of {takes}, not \"{}\"",
        value.escape_debug()
    ))
}

fn flag(name: &str, value: &str) -> Result<bool, Error> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(wrong(name, "true, false", value)),
    }
}

fn toggle(name: &str, value: &str) -> Result<Toggle, Error> {
    match value {
        "true" => Ok(Toggle::On),
        "false" => Ok(Toggle::Off),
        "mixed" => Ok(Toggle::Mixed),
        _ => Err(wrong(name, "true, false, mixed", value)),
    }
}

/// What `aria-current` takes.
pub(crate) const CURRENT: [&str; 7] = ["page", "step", "location", "date", "time", "true", "false"];

fn current(name: &str, value: &str) -> Result<Option<Current>, Error> {
    Ok(Some(match value {
        "page" => Current::Page,
        "step" => Current::Step,
        "location" => Current::Location,
        "date" => Current::Date,
        "time" => Current::Time,
        "true" => Current::Item,
        "false" => return Ok(None),
        _ => return Err(wrong(name, &CURRENT.join(", "), value)),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_role_reads_back_as_its_name() {
        for name in Role::names() {
            let role = Role::parse(name).unwrap_or(Role::Text);
            let canonical = match name {
                "image" => "img",
                "presentation" => "none",
                name => name,
            };
            assert_eq!(role.name(), Some(canonical));
            assert_eq!(role.check(), Ok(()));
        }
        assert_eq!(Role::Heading(5).name(), Some("heading"));
        assert_eq!(Role::RowGroup(RowGroup::Head).name(), Some("rowgroup"));
        for own in [Role::Text, Role::Marker, Role::Run] {
            assert_eq!(own.name(), None);
            assert!(own.check().is_err());
        }
        for level in [0, 7] {
            assert!(Role::Heading(level).check().is_err());
        }
    }
}
