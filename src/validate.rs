//! Semantic validation for `.desktop` files.
//!
//! This module implements validation checks similar to `desktop-file-validate`
//! from the [desktop-file-utils](https://www.freedesktop.org/wiki/Software/desktop-file-utils/)
//! project. It validates `.desktop` files against the
//! [freedesktop.org Desktop Entry Specification](https://specifications.freedesktop.org/desktop-entry-spec/latest/).
//!
//! # Example
//!
//! ```
//! use desktop_edit::{Desktop, validate::{Validator, Severity}};
//! use std::str::FromStr;
//!
//! let input = "[Desktop Entry]\nName=Example\nType=Application\nExec=example\n";
//! let desktop = Desktop::from_str(input).unwrap();
//! let diagnostics = Validator::new().validate(&desktop);
//! assert!(diagnostics.is_empty());
//! ```

use crate::desktop::{Desktop, Entry, Group};
use rowan::TextRange;
use std::collections::HashSet;
use std::path::Path;

/// Severity level for a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// A hint or suggestion.
    Hint,
    /// A warning about deprecated or discouraged usage.
    Warning,
    /// A fatal error that makes the file invalid.
    Error,
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Severity::Hint => write!(f, "hint"),
            Severity::Warning => write!(f, "warning"),
            Severity::Error => write!(f, "error"),
        }
    }
}

/// A diagnostic message produced by validation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Diagnostic {
    /// The severity of this diagnostic.
    pub severity: Severity,
    /// The diagnostic message.
    pub message: String,
    /// The text range where the issue was found, if available.
    pub range: Option<TextRange>,
    /// An optional diagnostic code for categorization.
    pub code: Option<String>,
}

impl std::fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.severity, self.message)
    }
}

/// Known valid `Type` values per the desktop entry specification.
const VALID_TYPES: &[&str] = &["Application", "Link", "Directory"];

/// KDE-reserved `Type` values.
const KDE_RESERVED_TYPES: &[&str] = &["Service", "ServiceType", "FSDevice"];

/// Deprecated `Type` values.
const DEPRECATED_TYPES: &[&str] = &["MimeType"];

/// Keys specific to `Type=Application`.
const APPLICATION_KEYS: &[&str] = &[
    "TryExec",
    "Exec",
    "Path",
    "Terminal",
    "Actions",
    "MimeType",
    "Categories",
    "Implements",
    "Keywords",
    "StartupNotify",
    "StartupWMClass",
    "DBusActivatable",
    "PrefersNonDefaultGPU",
    "SingleMainWindow",
];

/// Keys specific to `Type=Link`.
const LINK_KEYS: &[&str] = &["URL"];

/// Deprecated keys.
const DEPRECATED_KEYS: &[&str] = &[
    "Encoding",
    "MiniIcon",
    "TerminalOptions",
    "Protocols",
    "Extensions",
    "BinaryPattern",
    "MapNotify",
    "SwallowTitle",
    "SwallowExec",
    "SortOrder",
    "FilePattern",
];

/// Registered desktop environment names for OnlyShowIn/NotShowIn.
const REGISTERED_ENVIRONMENTS: &[&str] = &[
    "COSMIC",
    "GNOME",
    "GNOME-Classic",
    "GNOME-Flashback",
    "KDE",
    "LXDE",
    "LXQt",
    "MATE",
    "Phosh",
    "Razor",
    "ROX",
    "TDE",
    "Unity",
    "XFCE",
    "EDE",
    "Cinnamon",
    "Pantheon",
    "Budgie",
    "Enlightenment",
    "DDE",
    "Endless",
    "Old",
];

/// Registered main categories.
const MAIN_CATEGORIES: &[&str] = &[
    "AudioVideo",
    "Development",
    "Education",
    "Game",
    "Graphics",
    "Network",
    "Office",
    "Science",
    "Settings",
    "System",
    "Utility",
];

/// Registered additional categories.
const ADDITIONAL_CATEGORIES: &[&str] = &[
    "Building",
    "Debugger",
    "IDE",
    "GUIDesigner",
    "Profiling",
    "RevisionControl",
    "Translation",
    "Calendar",
    "ContactManagement",
    "Database",
    "Dictionary",
    "Chart",
    "Email",
    "Finance",
    "FlowChart",
    "PDA",
    "ProjectManagement",
    "Presentation",
    "Spreadsheet",
    "WordProcessor",
    "2DGraphics",
    "VectorGraphics",
    "RasterGraphics",
    "3DGraphics",
    "Scanning",
    "OCR",
    "Photography",
    "Publishing",
    "Viewer",
    "TextTools",
    "DesktopSettings",
    "HardwareSettings",
    "Printing",
    "PackageManager",
    "Dialup",
    "InstantMessaging",
    "Chat",
    "IRCClient",
    "Feed",
    "FileTransfer",
    "HamRadio",
    "News",
    "P2P",
    "RemoteAccess",
    "Telephony",
    "TelephonyTools",
    "VideoConference",
    "WebBrowser",
    "WebDevelopment",
    "Midi",
    "Mixer",
    "Sequencer",
    "Tuner",
    "TV",
    "AudioVideoEditing",
    "Player",
    "Recorder",
    "DiscBurning",
    "ActionGame",
    "AdventureGame",
    "ArcadeGame",
    "BoardGame",
    "BlocksGame",
    "CardGame",
    "KidsGame",
    "LogicGame",
    "RolePlaying",
    "Shooter",
    "Simulation",
    "SportsGame",
    "StrategyGame",
    "Art",
    "Construction",
    "Music",
    "Languages",
    "ArtificialIntelligence",
    "Astronomy",
    "Biology",
    "Chemistry",
    "ComputerScience",
    "DataVisualization",
    "Economy",
    "Electricity",
    "Geography",
    "Geology",
    "Geoscience",
    "History",
    "Humanities",
    "ImageProcessing",
    "Literature",
    "Maps",
    "Math",
    "NumericalAnalysis",
    "MedicalSoftware",
    "Physics",
    "Robotics",
    "Spirituality",
    "Sports",
    "ParallelComputing",
    "Amusement",
    "Archiving",
    "Compression",
    "Electronics",
    "Emulator",
    "Engineering",
    "FileTools",
    "FileManager",
    "TerminalEmulator",
    "Filesystem",
    "Monitor",
    "Security",
    "Accessibility",
    "Calculator",
    "Clock",
    "TextEditor",
    "Documentation",
    "Adult",
    "Core",
    "KDE",
    "GNOME",
    "XFCE",
    "GTK",
    "Qt",
    "Motif",
    "Java",
    "ConsoleOnly",
];

/// Categories that require OnlyShowIn.
const CATEGORIES_REQUIRING_ONLYSHOWIN: &[&str] = &["Screensaver", "TrayIcon", "Applet", "Shell"];

/// Deprecated Exec field codes.
const DEPRECATED_FIELD_CODES: &[char] = &['d', 'D', 'n', 'N', 'v', 'm'];

/// Valid Exec field codes.
const VALID_FIELD_CODES: &[char] = &['f', 'F', 'u', 'U', 'i', 'c', 'k', '%'];

/// Valid Version values.
const VALID_VERSIONS: &[&str] = &[
    "1.0", "1.1", "1.2", "1.3", "1.4", "1.5", "0.9.3", "0.9.4", "0.9.5", "0.9.6", "0.9.7", "0.9.8",
];

/// Validator for `.desktop` files.
///
/// Validates a parsed [`Desktop`] file against the freedesktop.org Desktop Entry
/// Specification and produces a list of [`Diagnostic`]s.
#[derive(Debug, Clone)]
pub struct Validator {
    /// Optional filename, used for DBusActivatable filename checks.
    filename: Option<String>,
}

impl Default for Validator {
    fn default() -> Self {
        Self::new()
    }
}

impl Validator {
    /// Create a new validator.
    pub fn new() -> Self {
        Self { filename: None }
    }

    /// Set the filename for checks that depend on it (e.g. DBusActivatable).
    pub fn with_filename(mut self, filename: impl Into<String>) -> Self {
        self.filename = Some(filename.into());
        self
    }

    /// Validate a parsed desktop file, returning all diagnostics.
    pub fn validate(&self, desktop: &Desktop) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();

        let groups: Vec<Group> = desktop.groups().collect();

        if groups.is_empty() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                message: "file contains no groups".to_string(),
                range: None,
                code: None,
            });
            return diagnostics;
        }

        // First group must be "Desktop Entry" (or deprecated "KDE Desktop Entry")
        let first_group_name = groups[0].name();
        match first_group_name.as_deref() {
            Some("Desktop Entry") => {}
            Some("KDE Desktop Entry") => {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    message: "use of \"[KDE Desktop Entry]\" is deprecated, use \"[Desktop Entry]\" instead".to_string(),
                    range: Some(groups[0].syntax().text_range()),
                    code: None,
                });
            }
            Some(name) => {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    message: format!("first group must be \"Desktop Entry\", got \"{}\"", name),
                    range: Some(groups[0].syntax().text_range()),
                    code: None,
                });
            }
            None => {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    message: "first group has no name".to_string(),
                    range: Some(groups[0].syntax().text_range()),
                    code: None,
                });
            }
        }

        // Get the main group's Type for type-specific checks
        let main_group = &groups[0];
        let entry_type = main_group.get("Type");

        // Validate each group
        let mut action_names_declared: Vec<String> = Vec::new();
        let mut action_groups_found: HashSet<String> = HashSet::new();
        let mut implements_interfaces: Vec<String> = Vec::new();

        // Collect declared Actions and Implements from main group
        if let Some(actions_value) = main_group.get("Actions") {
            for action in actions_value.split(';') {
                let action = action.trim();
                if !action.is_empty() {
                    action_names_declared.push(action.to_string());
                }
            }
        }
        if let Some(implements_value) = main_group.get("Implements") {
            for iface in implements_value.split(';') {
                let iface = iface.trim();
                if !iface.is_empty() {
                    implements_interfaces.push(iface.to_string());
                }
            }
        }

        for (i, group) in groups.iter().enumerate() {
            let group_name = group.name().unwrap_or_default();

            // Validate group names (non-first groups)
            if i > 0 {
                self.validate_group_name(
                    &group_name,
                    group,
                    &implements_interfaces,
                    &mut action_groups_found,
                    &mut diagnostics,
                );
            }

            // Validate entries within the group
            self.validate_group_entries(group, i == 0, entry_type.as_deref(), &mut diagnostics);
        }

        // Check that all declared actions have corresponding groups
        for action_name in &action_names_declared {
            if !action_groups_found.contains(action_name.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    message: format!(
                        "action \"{}\" is listed in Actions but has no corresponding [Desktop Action {}] group",
                        action_name, action_name
                    ),
                    range: Some(main_group.syntax().text_range()),
                    code: None,
                });
            }
        }

        // Required keys in main group
        self.validate_required_keys(main_group, entry_type.as_deref(), &mut diagnostics);

        diagnostics
    }

    fn validate_group_name(
        &self,
        name: &str,
        group: &Group,
        implements_interfaces: &[String],
        action_groups_found: &mut HashSet<String>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        if let Some(action_name) = name.strip_prefix("Desktop Action ") {
            // Validate action name characters (alphanumeric and hyphen)
            if !action_name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    message: format!(
                        "action name \"{}\" contains invalid characters (only alphanumeric and hyphen allowed)",
                        action_name
                    ),
                    range: Some(group.syntax().text_range()),
                    code: None,
                });
            }
            action_groups_found.insert(action_name.to_string());
        } else if implements_interfaces.contains(&name.to_string()) {
            // DBus interface group — allowed
        } else if !name.starts_with("X-") {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                message: format!(
                    "group name \"{}\" is not a valid Desktop Action, DBus interface, or X- extension",
                    name
                ),
                range: Some(group.syntax().text_range()),
                code: None,
            });
        }

        // Validate group name characters (ASCII, no [ ] or control chars)
        for ch in name.chars() {
            if ch == '[' || ch == ']' || ch.is_ascii_control() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    message: format!(
                        "group name \"{}\" contains invalid character '{}'",
                        name,
                        ch.escape_default()
                    ),
                    range: Some(group.syntax().text_range()),
                    code: None,
                });
                break;
            }
        }
    }

    fn validate_required_keys(
        &self,
        main_group: &Group,
        entry_type: Option<&str>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        // Type is always required
        if main_group.get("Type").is_none() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                message: "required key \"Type\" is missing in group \"Desktop Entry\"".to_string(),
                range: Some(main_group.syntax().text_range()),
                code: None,
            });
        }

        // Name is required
        if main_group.get("Name").is_none() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                message: "required key \"Name\" is missing in group \"Desktop Entry\"".to_string(),
                range: Some(main_group.syntax().text_range()),
                code: None,
            });
        }

        // Type-specific required keys
        match entry_type {
            Some("Application") => {
                let has_dbus_activatable = main_group
                    .get("DBusActivatable")
                    .map(|v| v == "true")
                    .unwrap_or(false);
                if main_group.get("Exec").is_none() && !has_dbus_activatable {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        message: "required key \"Exec\" is missing for Type=Application"
                            .to_string(),
                        range: Some(main_group.syntax().text_range()),
                        code: None,
                    });
                }
            }
            Some("Link") => {
                if main_group.get("URL").is_none() {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        message: "required key \"URL\" is missing for Type=Link".to_string(),
                        range: Some(main_group.syntax().text_range()),
                        code: None,
                    });
                }
            }
            _ => {}
        }
    }

    fn validate_group_entries(
        &self,
        group: &Group,
        is_main_group: bool,
        entry_type: Option<&str>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let mut seen_keys: HashSet<String> = HashSet::new();
        let mut has_only_show_in = false;
        let mut has_not_show_in = false;

        for entry in group.entries() {
            let Some(key) = entry.key() else {
                continue;
            };
            let locale = entry.locale();

            // Build a full key identifier for duplicate detection
            let full_key = match &locale {
                Some(loc) => format!("{}[{}]", key, loc),
                None => key.clone(),
            };

            // Duplicate key check
            if !seen_keys.insert(full_key.clone()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    message: format!("duplicate key \"{}\"", full_key),
                    range: Some(entry.syntax().text_range()),
                    code: None,
                });
            }

            // Localized key requires base key
            if locale.is_some() && !seen_keys.contains(&key) && group.get(&key).is_none() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    message: format!(
                        "localized key \"{}\" exists without non-localized base key \"{}\"",
                        full_key, key
                    ),
                    range: Some(entry.syntax().text_range()),
                    code: None,
                });
            }

            // Skip further value-level checks for localized entries
            if locale.is_some() {
                continue;
            }

            let value = entry.value().unwrap_or_default();

            // Validate key name characters
            if !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    message: format!(
                        "key name \"{}\" contains invalid characters (only A-Za-z0-9 and hyphen allowed)",
                        key
                    ),
                    range: Some(entry.syntax().text_range()),
                    code: None,
                });
            }

            // Deprecated keys
            if DEPRECATED_KEYS.contains(&key.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    message: format!("key \"{}\" is deprecated", key),
                    range: Some(entry.syntax().text_range()),
                    code: None,
                });
            }

            // Main group value-level checks
            if is_main_group {
                self.validate_main_group_entry(
                    &key,
                    &value,
                    &entry,
                    entry_type,
                    &mut has_only_show_in,
                    &mut has_not_show_in,
                    diagnostics,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn validate_main_group_entry(
        &self,
        key: &str,
        value: &str,
        entry: &Entry,
        entry_type: Option<&str>,
        has_only_show_in: &mut bool,
        has_not_show_in: &mut bool,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let range = Some(entry.syntax().text_range());

        match key {
            "Type" => {
                self.validate_type_value(value, range, diagnostics);
            }
            "Version" => {
                if !VALID_VERSIONS.contains(&value) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Warning,
                        message: format!("unknown Version value \"{}\"", value),
                        range,
                        code: None,
                    });
                }
            }
            "NoDisplay"
            | "Hidden"
            | "Terminal"
            | "StartupNotify"
            | "PrefersNonDefaultGPU"
            | "SingleMainWindow"
            | "DBusActivatable" => {
                self.validate_boolean(key, value, range, diagnostics);
            }
            "OnlyShowIn" => {
                if *has_not_show_in {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        message: "OnlyShowIn and NotShowIn cannot both be present".to_string(),
                        range,
                        code: None,
                    });
                }
                *has_only_show_in = true;
                self.validate_show_in_values(key, value, range, diagnostics);
            }
            "NotShowIn" => {
                if *has_only_show_in {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        message: "OnlyShowIn and NotShowIn cannot both be present".to_string(),
                        range,
                        code: None,
                    });
                }
                *has_not_show_in = true;
                self.validate_show_in_values(key, value, range, diagnostics);
            }
            "Exec" | "TryExec" => {
                if key == "Exec" {
                    self.validate_exec_value(value, range, diagnostics);
                }
            }
            "Icon" => {
                self.validate_icon_value(value, range, diagnostics);
            }
            "Categories" => {
                self.validate_categories(value, range, diagnostics);
            }
            "MimeType" => {
                self.validate_mime_types(value, range, diagnostics);
            }
            "Actions" => {
                self.validate_actions_value(value, range, diagnostics);
            }
            "Implements" => {
                self.validate_implements_value(value, range, diagnostics);
            }
            "Path" => {
                if !value.starts_with('/') {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Warning,
                        message: "\"Path\" should be an absolute path".to_string(),
                        range,
                        code: None,
                    });
                }
            }
            _ => {}
        }

        // Type-specific key restrictions
        if let Some(entry_type) = entry_type {
            self.validate_key_for_type(key, entry_type, range, diagnostics);
        }
    }

    fn validate_type_value(
        &self,
        value: &str,
        range: Option<TextRange>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        if VALID_TYPES.contains(&value) {
            return;
        }
        if KDE_RESERVED_TYPES.contains(&value) {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                message: format!("type \"{}\" is a KDE-reserved type", value),
                range,
                code: None,
            });
            return;
        }
        if DEPRECATED_TYPES.contains(&value) {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                message: format!("type \"{}\" is deprecated", value),
                range,
                code: None,
            });
            return;
        }
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            message: format!("unknown Type value \"{}\"", value),
            range,
            code: None,
        });
    }

    fn validate_boolean(
        &self,
        key: &str,
        value: &str,
        range: Option<TextRange>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        match value {
            "true" | "false" => {}
            "0" | "1" => {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    message: format!(
                        "boolean key \"{}\" uses deprecated value \"{}\", use \"true\" or \"false\"",
                        key, value
                    ),
                    range,
                    code: None,
                });
            }
            _ => {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    message: format!(
                        "boolean key \"{}\" has invalid value \"{}\", expected \"true\" or \"false\"",
                        key, value
                    ),
                    range,
                    code: None,
                });
            }
        }
    }

    fn validate_show_in_values(
        &self,
        key: &str,
        value: &str,
        range: Option<TextRange>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for item in value.split(';') {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }
            if !REGISTERED_ENVIRONMENTS.contains(&item) && !item.starts_with("X-") {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    message: format!(
                        "unregistered desktop environment \"{}\" in \"{}\"",
                        item, key
                    ),
                    range,
                    code: None,
                });
            }
        }
    }

    fn validate_exec_value(
        &self,
        value: &str,
        range: Option<TextRange>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let mut file_arg_count = 0;
        let mut chars = value.chars().peekable();
        let mut in_quote = false;

        while let Some(ch) = chars.next() {
            if ch == '"' {
                in_quote = !in_quote;
            } else if ch == '%' {
                if let Some(&code) = chars.peek() {
                    chars.next();
                    if code == '%' {
                        // Escaped %, fine
                    } else if DEPRECATED_FIELD_CODES.contains(&code) {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Warning,
                            message: format!("deprecated field code \"%{}\" in Exec", code),
                            range,
                            code: None,
                        });
                    } else if VALID_FIELD_CODES.contains(&code) {
                        if matches!(code, 'f' | 'F' | 'u' | 'U') {
                            file_arg_count += 1;
                        }
                    } else {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            message: format!("unknown field code \"%{}\" in Exec", code),
                            range,
                            code: None,
                        });
                    }
                } else {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        message: "Exec value ends with lone \"%\"".to_string(),
                        range,
                        code: None,
                    });
                }
            }
        }

        if in_quote {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                message: "unclosed quote in Exec value".to_string(),
                range,
                code: None,
            });
        }

        if file_arg_count > 1 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                message: "at most one %f, %u, %F, or %U field code allowed in Exec".to_string(),
                range,
                code: None,
            });
        }
    }

    fn validate_icon_value(
        &self,
        value: &str,
        range: Option<TextRange>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        if value.starts_with('/') {
            // Absolute path — should not have extension
            let path = Path::new(value);
            if let Some(ext) = path.extension() {
                let ext_str = ext.to_string_lossy();
                if matches!(ext_str.as_ref(), "png" | "xpm" | "svg" | "svgz") {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Warning,
                        message: format!("icon path should not include extension \".{}\"", ext_str),
                        range,
                        code: None,
                    });
                }
            }
        } else {
            // Icon name — no path separators or extensions
            if value.contains('/') || value.contains('\\') {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    message: "icon name must not contain path separators".to_string(),
                    range,
                    code: None,
                });
            }
            let path = Path::new(value);
            if let Some(ext) = path.extension() {
                let ext_str = ext.to_string_lossy();
                if matches!(ext_str.as_ref(), "png" | "xpm" | "svg" | "svgz") {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Warning,
                        message: format!("icon name should not include extension \".{}\"", ext_str),
                        range,
                        code: None,
                    });
                }
            }
        }
    }

    fn validate_categories(
        &self,
        value: &str,
        range: Option<TextRange>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let categories: Vec<&str> = value.split(';').filter(|s| !s.trim().is_empty()).collect();

        let mut has_main_category = false;
        let mut main_category_count = 0;

        for cat in &categories {
            let cat = cat.trim();
            if MAIN_CATEGORIES.contains(&cat) {
                has_main_category = true;
                main_category_count += 1;
            } else if !ADDITIONAL_CATEGORIES.contains(&cat)
                && !CATEGORIES_REQUIRING_ONLYSHOWIN.contains(&cat)
                && !cat.starts_with("X-")
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    message: format!("unregistered category \"{}\"", cat),
                    range,
                    code: None,
                });
            }
        }

        if !has_main_category && !categories.is_empty() {
            diagnostics.push(Diagnostic {
                severity: Severity::Hint,
                message:
                    "no main category present; the application may appear in a \"catch-all\" menu"
                        .to_string(),
                range,
                code: None,
            });
        }

        if main_category_count > 1 {
            diagnostics.push(Diagnostic {
                severity: Severity::Hint,
                message:
                    "multiple main categories present; the application may appear in multiple menus"
                        .to_string(),
                range,
                code: None,
            });
        }

        // Trailing semicolon check
        if !value.is_empty() && !value.ends_with(';') {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                message: "Categories value should end with a semicolon".to_string(),
                range,
                code: None,
            });
        }
    }

    fn validate_mime_types(
        &self,
        value: &str,
        range: Option<TextRange>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let mut seen = HashSet::new();
        for mime in value.split(';') {
            let mime = mime.trim();
            if mime.is_empty() {
                continue;
            }
            if !seen.insert(mime) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    message: format!("duplicate MIME type \"{}\"", mime),
                    range,
                    code: None,
                });
            }
            // Basic MIME type validation: should contain exactly one /
            if mime.matches('/').count() != 1 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    message: format!("invalid MIME type \"{}\"", mime),
                    range,
                    code: None,
                });
            }
        }

        // Trailing semicolon check
        if !value.is_empty() && !value.ends_with(';') {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                message: "MimeType value should end with a semicolon".to_string(),
                range,
                code: None,
            });
        }
    }

    fn validate_actions_value(
        &self,
        value: &str,
        range: Option<TextRange>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for action in value.split(';') {
            let action = action.trim();
            if action.is_empty() {
                continue;
            }
            if !action
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    message: format!(
                        "action identifier \"{}\" contains invalid characters",
                        action
                    ),
                    range,
                    code: None,
                });
            }
        }

        // Trailing semicolon check
        if !value.is_empty() && !value.ends_with(';') {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                message: "Actions value should end with a semicolon".to_string(),
                range,
                code: None,
            });
        }
    }

    fn validate_implements_value(
        &self,
        value: &str,
        range: Option<TextRange>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for iface in value.split(';') {
            let iface = iface.trim();
            if iface.is_empty() {
                continue;
            }
            // DBus interface: at least two dot-separated elements, each starting
            // with a letter or underscore and containing only [A-Za-z0-9_]
            let parts: Vec<&str> = iface.split('.').collect();
            if parts.len() < 2 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    message: format!(
                        "invalid DBus interface name \"{}\" (must have at least two elements)",
                        iface
                    ),
                    range,
                    code: None,
                });
                continue;
            }
            for part in &parts {
                if part.is_empty() {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        message: format!(
                            "invalid DBus interface name \"{}\" (empty element)",
                            iface
                        ),
                        range,
                        code: None,
                    });
                    break;
                }
                let first = part.chars().next().unwrap();
                if !first.is_ascii_alphabetic() && first != '_' {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        message: format!(
                            "invalid DBus interface name \"{}\" (element \"{}\" must start with letter or underscore)",
                            iface, part
                        ),
                        range,
                        code: None,
                    });
                    break;
                }
                if !part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        message: format!(
                            "invalid DBus interface name \"{}\" (element \"{}\" contains invalid characters)",
                            iface, part
                        ),
                        range,
                        code: None,
                    });
                    break;
                }
            }
        }
    }

    fn validate_key_for_type(
        &self,
        key: &str,
        entry_type: &str,
        range: Option<TextRange>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        match entry_type {
            "Application" => {
                if LINK_KEYS.contains(&key) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        message: format!("key \"{}\" is not valid for Type=Application", key),
                        range,
                        code: None,
                    });
                }
            }
            "Link" => {
                if APPLICATION_KEYS.contains(&key) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        message: format!("key \"{}\" is not valid for Type=Link", key),
                        range,
                        code: None,
                    });
                }
            }
            "Directory" => {
                if APPLICATION_KEYS.contains(&key) || LINK_KEYS.contains(&key) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        message: format!("key \"{}\" is not valid for Type=Directory", key),
                        range,
                        code: None,
                    });
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn validate(input: &str) -> Vec<Diagnostic> {
        let desktop = Desktop::from_str(input).unwrap();
        Validator::new().validate(&desktop)
    }

    fn errors(diagnostics: &[Diagnostic]) -> Vec<&Diagnostic> {
        diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .collect()
    }

    fn warnings(diagnostics: &[Diagnostic]) -> Vec<&Diagnostic> {
        diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Warning)
            .collect()
    }

    fn hints(diagnostics: &[Diagnostic]) -> Vec<&Diagnostic> {
        diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Hint)
            .collect()
    }

    #[test]
    fn test_valid_application() {
        let diags = validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test\n");
        assert!(errors(&diags).is_empty(), "unexpected errors: {:?}", diags);
    }

    #[test]
    fn test_valid_link() {
        let diags = validate("[Desktop Entry]\nName=Test\nType=Link\nURL=https://example.com\n");
        assert!(errors(&diags).is_empty(), "unexpected errors: {:?}", diags);
    }

    #[test]
    fn test_valid_directory() {
        let diags = validate("[Desktop Entry]\nName=Test\nType=Directory\n");
        assert!(errors(&diags).is_empty(), "unexpected errors: {:?}", diags);
    }

    #[test]
    fn test_missing_type() {
        let diags = validate("[Desktop Entry]\nName=Test\n");
        let errs = errors(&diags);
        assert_eq!(errs.len(), 1);
        assert!(errs[0].message.contains("Type"));
    }

    #[test]
    fn test_missing_name() {
        let diags = validate("[Desktop Entry]\nType=Application\nExec=test\n");
        let errs = errors(&diags);
        assert_eq!(errs.len(), 1);
        assert!(errs[0].message.contains("Name"));
    }

    #[test]
    fn test_missing_exec_for_application() {
        let diags = validate("[Desktop Entry]\nName=Test\nType=Application\n");
        let errs = errors(&diags);
        assert_eq!(errs.len(), 1);
        assert!(errs[0].message.contains("Exec"));
    }

    #[test]
    fn test_dbus_activatable_no_exec_required() {
        let diags =
            validate("[Desktop Entry]\nName=Test\nType=Application\nDBusActivatable=true\n");
        let errs = errors(&diags);
        assert!(errs.is_empty(), "unexpected errors: {:?}", errs);
    }

    #[test]
    fn test_missing_url_for_link() {
        let diags = validate("[Desktop Entry]\nName=Test\nType=Link\n");
        let errs = errors(&diags);
        assert_eq!(errs.len(), 1);
        assert!(errs[0].message.contains("URL"));
    }

    #[test]
    fn test_unknown_type() {
        let diags = validate("[Desktop Entry]\nName=Test\nType=Bogus\nExec=test\n");
        let errs = errors(&diags);
        assert_eq!(errs.len(), 1);
        assert!(errs[0].message.contains("unknown Type"));
    }

    #[test]
    fn test_deprecated_type() {
        let diags = validate("[Desktop Entry]\nName=Test\nType=MimeType\nExec=test\n");
        let warns = warnings(&diags);
        assert!(warns.iter().any(|d| d.message.contains("deprecated")));
    }

    #[test]
    fn test_kde_reserved_type() {
        let diags = validate("[Desktop Entry]\nName=Test\nType=Service\nExec=test\n");
        let warns = warnings(&diags);
        assert!(warns.iter().any(|d| d.message.contains("KDE-reserved")));
    }

    #[test]
    fn test_invalid_boolean() {
        let diags =
            validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test\nTerminal=yes\n");
        let errs = errors(&diags);
        assert!(errs.iter().any(|d| d.message.contains("boolean")));
    }

    #[test]
    fn test_deprecated_boolean() {
        let diags =
            validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test\nTerminal=1\n");
        let warns = warnings(&diags);
        assert!(warns.iter().any(|d| d.message.contains("deprecated")));
    }

    #[test]
    fn test_only_show_in_and_not_show_in() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nOnlyShowIn=GNOME;\nNotShowIn=KDE;\n",
        );
        let errs = errors(&diags);
        assert!(errs
            .iter()
            .any(|d| d.message.contains("OnlyShowIn and NotShowIn")));
    }

    #[test]
    fn test_unregistered_environment() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nOnlyShowIn=FakeDE;\n",
        );
        let warns = warnings(&diags);
        assert!(warns
            .iter()
            .any(|d| d.message.contains("unregistered desktop environment")));
    }

    #[test]
    fn test_x_environment_ok() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nOnlyShowIn=X-Custom;\n",
        );
        assert!(warnings(&diags)
            .iter()
            .all(|d| !d.message.contains("unregistered")));
    }

    #[test]
    fn test_exec_deprecated_field_code() {
        let diags = validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test %d\n");
        let warns = warnings(&diags);
        assert!(warns
            .iter()
            .any(|d| d.message.contains("deprecated field code")));
    }

    #[test]
    fn test_exec_unknown_field_code() {
        let diags = validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test %z\n");
        let errs = errors(&diags);
        assert!(errs
            .iter()
            .any(|d| d.message.contains("unknown field code")));
    }

    #[test]
    fn test_exec_multiple_file_args() {
        let diags = validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test %f %u\n");
        let errs = errors(&diags);
        assert!(errs.iter().any(|d| d.message.contains("at most one")));
    }

    #[test]
    fn test_exec_unclosed_quote() {
        let diags =
            validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test \"unclosed\n");
        let errs = errors(&diags);
        assert!(errs.iter().any(|d| d.message.contains("unclosed quote")));
    }

    #[test]
    fn test_exec_lone_percent() {
        let diags = validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test %\n");
        let errs = errors(&diags);
        assert!(errs.iter().any(|d| d.message.contains("lone \"%\"")));
    }

    #[test]
    fn test_icon_with_extension() {
        let diags =
            validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test\nIcon=myicon.png\n");
        let warns = warnings(&diags);
        assert!(warns.iter().any(|d| d.message.contains("extension")));
    }

    #[test]
    fn test_icon_with_path_separator() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nIcon=path/to/icon\n",
        );
        let errs = errors(&diags);
        assert!(errs.iter().any(|d| d.message.contains("path separators")));
    }

    #[test]
    fn test_categories_no_main() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nCategories=TextEditor;\n",
        );
        let hs = hints(&diags);
        assert!(hs.iter().any(|d| d.message.contains("catch-all")));
    }

    #[test]
    fn test_categories_unregistered() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nCategories=Utility;Bogus;\n",
        );
        let warns = warnings(&diags);
        assert!(warns
            .iter()
            .any(|d| d.message.contains("unregistered category")));
    }

    #[test]
    fn test_categories_missing_trailing_semicolon() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nCategories=Utility\n",
        );
        let warns = warnings(&diags);
        assert!(warns.iter().any(|d| d.message.contains("semicolon")));
    }

    #[test]
    fn test_duplicate_keys() {
        let diags =
            validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test\nName=Other\n");
        let errs = errors(&diags);
        assert!(errs.iter().any(|d| d.message.contains("duplicate key")));
    }

    #[test]
    fn test_duplicate_mime_type() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nMimeType=text/plain;text/plain;\n",
        );
        let warns = warnings(&diags);
        assert!(warns.iter().any(|d| d.message.contains("duplicate MIME")));
    }

    #[test]
    fn test_invalid_mime_type() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nMimeType=notamimetype;\n",
        );
        let errs = errors(&diags);
        assert!(errs.iter().any(|d| d.message.contains("invalid MIME type")));
    }

    #[test]
    fn test_invalid_group_name() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\n\n[Bogus Group]\nName=X\n",
        );
        let errs = errors(&diags);
        assert!(errs
            .iter()
            .any(|d| d.message.contains("not a valid Desktop Action")));
    }

    #[test]
    fn test_x_group_ok() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\n\n[X-Custom]\nKey=Val\n",
        );
        let errs = errors(&diags);
        assert!(errs.is_empty(), "unexpected errors: {:?}", errs);
    }

    #[test]
    fn test_action_group_ok() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nActions=Play;\n\n[Desktop Action Play]\nName=Play\nExec=test --play\n",
        );
        let errs = errors(&diags);
        assert!(errs.is_empty(), "unexpected errors: {:?}", errs);
    }

    #[test]
    fn test_action_group_missing() {
        let diags =
            validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test\nActions=Play;\n");
        let errs = errors(&diags);
        assert!(errs.iter().any(|d| d.message.contains("no corresponding")));
    }

    #[test]
    fn test_key_not_valid_for_type() {
        let diags =
            validate("[Desktop Entry]\nName=Test\nType=Link\nURL=https://example.com\nExec=test\n");
        let errs = errors(&diags);
        assert!(errs
            .iter()
            .any(|d| d.message.contains("not valid for Type=Link")));
    }

    #[test]
    fn test_url_not_valid_for_application() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nURL=https://example.com\n",
        );
        let errs = errors(&diags);
        assert!(errs
            .iter()
            .any(|d| d.message.contains("not valid for Type=Application")));
    }

    #[test]
    fn test_deprecated_key() {
        let diags =
            validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test\nEncoding=UTF-8\n");
        let warns = warnings(&diags);
        assert!(warns.iter().any(|d| d.message.contains("deprecated")));
    }

    #[test]
    fn test_deprecated_first_group() {
        let diags = validate("[KDE Desktop Entry]\nName=Test\nType=Application\nExec=test\n");
        let warns = warnings(&diags);
        assert!(warns
            .iter()
            .any(|d| d.message.contains("KDE Desktop Entry")));
    }

    #[test]
    fn test_relative_path() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nPath=relative/path\n",
        );
        let warns = warnings(&diags);
        assert!(warns.iter().any(|d| d.message.contains("absolute path")));
    }

    #[test]
    fn test_valid_version() {
        let diags =
            validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test\nVersion=1.5\n");
        assert!(warnings(&diags)
            .iter()
            .all(|d| !d.message.contains("Version")));
    }

    #[test]
    fn test_unknown_version() {
        let diags =
            validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test\nVersion=2.0\n");
        let warns = warnings(&diags);
        assert!(warns.iter().any(|d| d.message.contains("unknown Version")));
    }

    #[test]
    fn test_invalid_dbus_interface() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nImplements=notvalid;\n",
        );
        let errs = errors(&diags);
        assert!(errs.iter().any(|d| d.message.contains("DBus interface")));
    }

    #[test]
    fn test_valid_dbus_interface() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nImplements=org.freedesktop.Example;\n",
        );
        let errs = errors(&diags);
        assert!(
            errs.iter().all(|d| !d.message.contains("DBus interface")),
            "unexpected errors: {:?}",
            errs
        );
    }

    #[test]
    fn test_exec_escaped_percent() {
        let diags = validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test %%\n");
        let errs = errors(&diags);
        assert!(errs.is_empty(), "unexpected errors: {:?}", errs);
    }

    #[test]
    fn test_localized_without_base() {
        let diags = validate("[Desktop Entry]\nName[de]=Test\nType=Application\nExec=test\n");
        // Should warn about missing base key for Name, plus error for missing Name
        let warns = warnings(&diags);
        assert!(warns
            .iter()
            .any(|d| d.message.contains("without non-localized base key")));
    }

    #[test]
    fn test_multiple_main_categories() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nCategories=Utility;Network;\n",
        );
        let hs = hints(&diags);
        assert!(hs
            .iter()
            .any(|d| d.message.contains("multiple main categories")));
    }

    #[test]
    fn test_icon_absolute_path_ok() {
        let diags = validate(
            "[Desktop Entry]\nName=Test\nType=Application\nExec=test\nIcon=/usr/share/icons/myicon\n",
        );
        let errs = errors(&diags);
        let warns = warnings(&diags);
        assert!(errs.iter().all(|d| !d.message.contains("icon")));
        assert!(warns.iter().all(|d| !d.message.contains("icon")));
    }

    #[test]
    fn test_icon_name_ok() {
        let diags =
            validate("[Desktop Entry]\nName=Test\nType=Application\nExec=test\nIcon=myicon\n");
        let errs = errors(&diags);
        let warns = warnings(&diags);
        assert!(errs.iter().all(|d| !d.message.contains("icon")));
        assert!(warns.iter().all(|d| !d.message.contains("icon")));
    }
}
