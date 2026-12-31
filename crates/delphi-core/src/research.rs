//! Research results and role identity for host agents (`specs/066` §4, §5, §7): the shapes, the status a captured claim
//! may have, and the one sanitiser every identity string passes through.
//!
//! Nothing here fetches, writes or dispatches. Source trust is a *policy* (`CapturePolicy`); it is never an input to a
//! claim's status (`specs/052`, `specs/066` §5).

use crate::knowledge_status::Status;
use serde::{Deserialize, Serialize};

/// `request_research`'s `depth`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Depth {
    #[default]
    Quick,
    Survey,
    Deep,
}

impl Depth {
    /// The hard step budget (`specs/066` §5). A job that reaches it returns `partial`; there are no hidden retries.
    pub fn max_steps(self) -> u32 {
        match self {
            Depth::Quick => 5,
            Depth::Survey => 15,
            Depth::Deep => 30,
        }
    }

    pub fn parse(s: &str) -> Option<Depth> {
        match s {
            "quick" => Some(Depth::Quick),
            "survey" => Some(Depth::Survey),
            "deep" => Some(Depth::Deep),
            _ => None,
        }
    }
}

/// What the daemon has recorded about a research claim. The status comes from this and from nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimState {
    /// Captured on contact; no check has been queued.
    Captured,
    /// The validator has it queued or is working on it.
    Queued,
    /// A validator record or an operator ratification confirmed it.
    Confirmed,
    /// Two supported claims disagree and neither is resolved.
    Contradicted,
    /// A validator record or the operator refuted it.
    Refuted,
}

/// A research claim's knowledge status (`specs/052` §3.1). The source it came from is deliberately not a parameter.
pub fn claim_status(state: ClaimState) -> Status {
    match state {
        ClaimState::Captured => Status::Noted,
        ClaimState::Queued => Status::Checking,
        ClaimState::Confirmed => Status::Validated,
        ClaimState::Contradicted => Status::Contested,
        ClaimState::Refuted => Status::Disproved,
    }
}

/// What a trusted-list entry gives the research job (`specs/066` §5): ranking, capture and queue position, never status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapturePolicy {
    pub rank_bias: bool,
    pub auto_capture: bool,
    pub validator_fast_lane: bool,
}

pub fn capture_policy(trusted: bool) -> CapturePolicy {
    CapturePolicy { rank_bias: trusted, auto_capture: trusted, validator_fast_lane: trusted }
}

/// A cited claim in a research result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    pub id: String,
    pub assertion: String,
    pub source_ids: Vec<String>,
    pub quote: String,
    pub locator: String,
    pub retrieved: String,
    pub licence: String,
    pub knowledge_status: String,
    pub contested: bool,
    /// Provenance only: the source is on a trusted list. It does not change `knowledge_status`.
    #[serde(default)]
    pub from_trusted_source: bool,
}

/// Who answered, in the words of the console's badge (`specs/066` §7). Built by the daemon from the avatar library and the
/// theme pack; never from model or fetched text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub role: String,
    pub display_name: String,
    pub badge: String,
    pub hex: String,
    pub ansi256: u8,
    /// The same colour for a light terminal (`specs/087` §5.1); equal to `hex` until [`Identity::with_light`] sets it.
    #[serde(default = "grey_light_hex")]
    pub hex_light: String,
    #[serde(default = "grey_light_ansi")]
    pub ansi256_light: u8,
    /// Set when a host adopted the role (`get_agent`). It no longer changes how the line reads (`specs/087` §5.3, OD-5): an
    /// agent keeps one identity everywhere and every outside line ends `, via delphi)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    /// What a one-off agent is for (`specs/087` §4.3 item 4, OD-6): its specialization, shown in the role's place in the
    /// parenthetical. Absent for a defined role. `role` stays the base role (scope, tools and colour come from it); a label that
    /// would pass for a defined role never gets here ([`one_off_label`] drops it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// The longest label a one-off agent may wear (`spawn_agent_pack` already limits `specialization` to this).
pub const LABEL_MAX_CHARS: usize = 64;

/// The ids a one-off agent's label may not pass for: the thirteen core roles, the human operator and the reserved librarian.
/// A label equal to one of these, or to the active theme's display name for one of them, is not shown (see [`one_off_label`]).
pub const RESERVED_LABEL_IDS: [&str; 15] = ["orchestrator", "builder", "architect", "investigator", "scout", "strategist", "red-team", "writer", "messenger", "validator", "administrator", "assistant", "advocate", "librarian", "operator"];

/// How a label is compared with the reserved names: lower case, full-width Latin folded to ASCII, `-` and `_` read as spaces,
/// runs of spaces squeezed, and zero-width and soft-hyphen characters (which a hostile label could use to split a name) dropped.
fn label_key(s: &str) -> String {
    let folded: String = s
        .chars()
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}' | '\u{00ad}'))
        .map(|c| match c {
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
            '-' | '_' => ' ',
            c => c,
        })
        .collect::<String>()
        .to_lowercase();
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The label a one-off agent shows in the role's place (`specs/087` §4.3 item 4), or `None` when it must show its base role.
/// `label` is caller-written text, so it is sanitized like every identity string (control characters, bidirectional marks and
/// line separators removed, zero-width characters dropped, whitespace squeezed to single spaces, at most [`LABEL_MAX_CHARS`]).
/// `None` when nothing is left, or when the label, compared as [`label_key`] does, equals a reserved role id or any of
/// `core_names` (the active theme's display names for the core roles): a one-off can never wear a defined role's name in that
/// place. Look-alike letters from other scripts are not caught; a label is text without authority, and the colour and the
/// detail views still say what the agent's base role is.
pub fn one_off_label(label: &str, core_names: &[String]) -> Option<String> {
    // Parentheses and badge brackets become spaces: a label sits inside `Name (…, via delphi)`, and `x) (orchestrator` would forge
    // a second parenthetical that reads as a role.
    let clean: String = sanitize_identity_text(label, 4 * LABEL_MAX_CHARS)
        .chars()
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}' | '\u{00ad}'))
        .map(|c| if matches!(c, '(' | ')' | '\u{27e6}' | '\u{27e7}') { ' ' } else { c })
        .collect();
    let squeezed: String = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let shown: String = squeezed.chars().take(LABEL_MAX_CHARS).collect::<String>().trim().to_string();
    if shown.is_empty() {
        return None;
    }
    let key = label_key(&shown);
    if key.is_empty() || RESERVED_LABEL_IDS.iter().any(|r| label_key(r) == key) || core_names.iter().any(|n| label_key(n) == key) {
        return None;
    }
    Some(shown)
}

/// Markdown-escape the characters that would start emphasis, code, a link or HTML in text we did not write.
fn md_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if matches!(c, '\\' | '*' | '_' | '`' | '~' | '[' | ']' | '<' | '>' | '|' | '#') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn grey_light_hex() -> String {
    "#475569".to_string()
}

fn grey_light_ansi() -> u8 {
    240
}

/// Remove everything that could move a terminal or forge a second line: control characters (so ESC and OSC) and the
/// Unicode line and paragraph separators. Spaces stay; the length is capped.
pub fn sanitize_identity_text(s: &str, max_chars: usize) -> String {
    s.chars().filter(|c| !c.is_control() && !matches!(c, '\u{2028}' | '\u{2029}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')).take(max_chars).collect()
}

/// A role's badge, colour (`#rrggbb`) and nearest 256-colour, the same as the console's avatar library (`crates/delphi/src/avatar.rs`
/// is checked against this table by a test there). Each of the thirteen roles has its own look (`specs/087` §3); the investigator
/// no longer borrows the scout's. An unknown role gets the operator's. The light-terminal colours are in the library, not here (S3).
pub fn role_look(role: &str) -> (&'static str, &'static str, u8) {
    match role {
        "orchestrator" => ("⟦•─•⟧", "#a855f7", 135),
        "builder" => ("⟦•=•⟧", "#f59e0b", 214),
        "architect" => ("⟦•o•⟧", "#38bdf8", 81),
        "red-team" => ("⟦¬_¬⟧", "#ef4444", 203),
        "strategist" => ("⟦•u•⟧", "#14b8a6", 37),
        "scout" => ("⟦•••⟧", "#ffff00", 226),
        "administrator" => ("⟦•.•⟧", "#68798f", 243),
        "assistant" => ("⟦•‿•⟧", "#3b82f6", 75),
        "advocate" => ("⟦•^•⟧", "#f43f5e", 204),
        "messenger" => ("⟦•w•⟧", "#84cc16", 112),
        "validator" => ("⟦¬_•⟧", "#22c55e", 41),
        "writer" => ("⟦•_•⟧", "#fde68a", 222),
        "investigator" => ("⟦•_•⟧", "#f1f5f9", 255),
        _ => ("⟦•_•⟧", "#94a3b8", 110),
    }
}

/// The light-terminal colour (`#rrggbb`) and nearest 256-colour of a role: the avatar library's `chassis_rgb_light`
/// (`crates/delphi/src/avatar.rs` checks this table against it, as it does [`role_look`]). It is the colour a role's name and
/// glyphs are written in: every value reaches 4.5:1 on white, on solarized light and on the desktop app's light surfaces
/// (operator decision 2026-11-14: brighter than the first set, still WCAG AA). An unknown role gets the operator's deep slate.
pub fn role_look_light(role: &str) -> (&'static str, u8) {
    match role {
        "orchestrator" => ("#8f23f3", 93),
        "builder" => ("#ab4907", 130),
        "architect" => ("#076d9d", 25),
        "red-team" => ("#ce1010", 160),
        "strategist" => ("#067369", 23),
        "scout" => ("#6d6900", 58),
        "administrator" => ("#506888", 60),
        "assistant" => ("#0c4add", 26),
        "advocate" => ("#c80d64", 161),
        "messenger" => ("#416608", 58),
        "validator" => ("#0a7732", 29),
        "writer" => ("#765403", 94),
        "investigator" => ("#5a524a", 239),
        _ => ("#475569", 240),
    }
}

/// A role's fill on a light surface (`#rrggbb`): the colour of a chip, a bar or a badge's strokes, where its name is written in
/// [`role_look_light`]. Brighter than the text colour because a graphic needs 3:1 against its surface where text needs 4.5:1; a
/// dark face drawn on it (`#1c1917`, or black) reaches 4.5:1. The avatar library holds the same table (`fill_rgb_light`) and its
/// tests hold both rules. An unknown role gets the operator's.
pub fn role_fill_light(role: &str) -> &'static str {
    match role {
        "orchestrator" => "#ab59f6",
        "builder" => "#d95c09",
        "architect" => "#088ac7",
        "red-team" => "#f13e3e",
        "strategist" => "#089285",
        "scout" => "#8a8600",
        "administrator" => "#6a84a7",
        "assistant" => "#497cf5",
        "advocate" => "#f22c88",
        "messenger" => "#5b900c",
        "validator" => "#0c963f",
        "writer" => "#ac7904",
        "investigator" => "#8d8074",
        _ => "#73849a",
    }
}

impl Identity {
    /// An identity whose every string has been through [`sanitize_identity_text`]. `hex` must be `#rrggbb` or it falls back to grey.
    pub fn new(role: &str, display_name: &str, badge: &str, hex: &str, ansi256: u8, via: Option<&str>) -> Identity {
        let hex_ok = hex.len() == 7 && hex.starts_with('#') && hex[1..].chars().all(|c| c.is_ascii_hexdigit());
        Identity {
            role: sanitize_identity_text(role, 40),
            display_name: sanitize_identity_text(display_name, 40),
            badge: sanitize_identity_text(badge, 8),
            hex: if hex_ok { hex.to_string() } else { "#94a3b8".to_string() },
            ansi256,
            hex_light: if hex_ok { hex.to_string() } else { grey_light_hex() },
            ansi256_light: ansi256,
            via: via.map(|v| sanitize_identity_text(v, 40)).filter(|v| !v.is_empty()).map(|_| "delphi".to_string()),
            label: None,
        }
    }

    /// Make this a one-off agent whose line shows `label` where the role goes (`specs/087` §4.3 item 4, OD-6). The label goes
    /// through [`one_off_label`]: one that would pass for a defined role, or is empty after sanitizing, leaves the identity
    /// showing its base role. `role` is untouched either way.
    pub fn with_label(mut self, label: &str, core_names: &[String]) -> Identity {
        self.label = one_off_label(label, core_names);
        self
    }

    /// What the parenthetical shows: the one-off agent's label, or the role.
    pub fn shown_role(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.role)
    }

    /// The light-terminal colour pair (`specs/087` §5.1). A `hex` that is not `#rrggbb` leaves the pair as it was.
    pub fn with_light(mut self, hex_light: &str, ansi256_light: u8) -> Identity {
        if hex_light.len() == 7 && hex_light.starts_with('#') && hex_light[1..].chars().all(|c| c.is_ascii_hexdigit()) {
            self.hex_light = hex_light.to_string();
            self.ansi256_light = ansi256_light;
        }
        self
    }

    /// The badge as plain ASCII of the same five columns (`specs/087` §6.2): `⟦•─•⟧` becomes `[0-0]`. For a host whose terminal
    /// or font cannot draw the Unicode badge (`[mcp] badge_ascii`, `DELPHI_ASCII_BADGES=1`). The name and role are untouched.
    pub fn ascii(mut self) -> Identity {
        self.badge = crate::ascii_badge::ascii_cells(&self.badge);
        // A label is free text: any non-ASCII character becomes `?`, so it cannot widen a row (`specs/087` §4.3 item 4).
        self.label = self.label.map(|l| crate::ascii_badge::ascii_text(&l));
        self
    }

    /// The plain signature: `⟦•_•⟧ Name (role, via delphi)`. Inside the console the same line has no notice; outside it ends
    /// `, via delphi)` and nothing else tells the two apart (`specs/087` §5.3, decided by the operator, OD-5).
    pub fn signature(&self) -> String {
        format!("{} {} ({}, via delphi)", self.badge, self.display_name, self.shown_role())
    }

    /// The ANSI variant: the badge and name in the role's 256-colour (the light pair when `light`), bold name. Built only from
    /// sanitised fields.
    pub fn styled(&self, light: bool) -> String {
        let c = format!("\u{1b}[38;5;{}m", if light { self.ansi256_light } else { self.ansi256 });
        format!("{c}{}\u{1b}[0m {c}\u{1b}[1m{}\u{1b}[0m ({}, via delphi)", self.badge, self.display_name, self.shown_role())
    }

    /// The markdown variant: the whole line in bold, badge, name, role and notice (`specs/087` §12, 087-A1).
    pub fn markdown(&self) -> String {
        // A role id is plain; a label is text we did not write, so its markdown characters are escaped. The badge's are escaped
        // too (`*`, `_` and `~` are allowed face cells, §6.2), so a face cannot end the bold early or strike text out.
        let shown = if self.label.is_some() { md_escape(self.shown_role()) } else { self.role.clone() };
        format!("**{} {} ({}, via delphi)**", md_escape(&self.badge), self.display_name.replace(['*', '`', '_'], ""), shown)
    }

    /// The line a host prints: the form `style` names (`plain`, `ansi` or `markdown`), in the colour pair `light` names.
    pub fn display(&self, style: &str, light: bool) -> String {
        match style {
            "ansi" => self.styled(light),
            "markdown" => self.markdown(),
            _ => self.signature(),
        }
    }

    /// The agent header and what the agent said, as one block (`specs/087` §12, 087-A1): the header line of [`Self::display`],
    /// then the text on the very next line, with no blank line between. In markdown the line ends in a hard break (two spaces),
    /// so a renderer keeps the two lines apart; plain and ANSI end it with a newline only. An empty `text` is the header alone.
    /// The text goes through [`render_block`], so the block has one header (`specs/087` §14.3 item 1).
    pub fn header_block(&self, style: &str, light: bool, text: &str) -> String {
        render_block(&self.display(style, light), style, text)
    }

    /// `── Name (role) takes over: reason ──`, served when the speaker changes (`specs/087` §5.4). The reason is the host's or
    /// the task's own words, squeezed to one line and cut; advisory text, never an instruction.
    pub fn boundary_line(&self, reason: &str) -> String {
        let reason = sanitize_identity_text(reason, 400).split_whitespace().collect::<Vec<_>>().join(" ");
        let reason: String = reason.chars().take(120).collect();
        let reason = if reason.is_empty() { "the next step".to_string() } else { reason };
        format!("── {} ({}) takes over: {} ──", self.display_name, self.shown_role(), reason)
    }

    /// The matching line for when control comes back.
    pub fn return_line(&self) -> String {
        format!("── {} ({}) hands back ──", self.display_name, self.shown_role())
    }
}

// ---- `specs/087` §14.3 item 1 (087-A3): the shared renderer, one header per message ----

/// The mark put before a payload line that is shown as text, not as a header or a delimiter (`specs/087` §14.3 item 1). On a
/// terminal it is visible, so the line cannot pass for one of the renderer's own; in markdown it is itself escaped (`\\`), so it
/// shows as a visible `\` too.
pub const ESCAPE_MARK: char = '\\';

/// Opening and closing brackets a badge is drawn with, or that look like them (`specs/087` §14.3 item 1: a look-alike badge is
/// header-shaped too, so it is shown as text, never as a header).
const BADGE_OPEN: [char; 9] = ['⟦', '〚', '⟬', '【', '〖', '［', '⦃', '⟪', '['];
const BADGE_CLOSE: [char; 9] = ['⟧', '〛', '⟭', '】', '〗', '］', '⦄', '⟫', ']'];

/// Whether `line` is shaped like an agent header (`specs/087` §14.3 item 1): a badge-led display line (`⟦…⟧ `, the five-column
/// ASCII badge `[…] `, or a look-alike bracket pair), a relay line (which starts with the messenger's badge), or either in bold or
/// other emphasis (`**…**`, `__…__`, `*…*`, `_…_`), after a blockquote or list marker. Backslash escapes in the badge, as
/// [`Identity::markdown`] writes them, do not hide it.
pub fn header_shaped(line: &str) -> bool {
    let mut s = line.trim_start();
    // Container and emphasis prefixes a markdown reader strips before it sees the badge.
    loop {
        let t = s.trim_start();
        let next = ["> ", ">", "- ", "+ ", "* ", "**", "__", "*", "_"].iter().find_map(|p| t.strip_prefix(p));
        match next {
            Some(rest) if rest.len() < t.len() => s = rest,
            _ => break,
        }
    }
    let s = s.trim_start();
    // A line the renderer marked starts with the mark and is text. The one header that starts with a backslash is the markdown
    // ASCII badge, `\[\~\_\~\] `, whose closing bracket is escaped too.
    if let Some(rest) = s.strip_prefix(ESCAPE_MARK) {
        if !(rest.starts_with('[') && rest.contains("\\]")) {
            return false;
        }
    }
    let s: String = s.chars().take(32).filter(|c| *c != ESCAPE_MARK).collect();
    let mut cs = s.chars();
    let Some(open) = cs.next() else { return false };
    let Some(k) = BADGE_OPEN.iter().position(|c| *c == open) else {
        return false;
    };
    let rest: Vec<char> = cs.collect();
    let Some(i) = rest.iter().position(|c| BADGE_CLOSE.contains(c)) else {
        return false;
    };
    // A real badge has three cells; up to eight allows the escaped and look-alike forms. `[` alone needs exactly three cells, so
    // `[x] done` and `[ ] todo` are not badges.
    let cells = if k == BADGE_OPEN.len() - 1 { i == 3 } else { i <= 8 };
    cells && rest.get(i + 1) == Some(&' ')
}

/// Whether `line` is shaped like a delimiter that could open or close a block (`specs/087` §14.3 item 1): a code fence (three or
/// more backticks or tildes, at any indent, after a blockquote marker or not), or a thematic break or setext underline (`---`,
/// `***`, `___`, `===`, spaced or not).
pub fn delimiter_shaped(line: &str) -> bool {
    let mut s = line.trim();
    while let Some(rest) = s.strip_prefix('>') {
        s = rest.trim_start();
    }
    if s.starts_with("```") || s.starts_with("~~~") {
        return true;
    }
    let marks: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    marks.len() >= 3 && ['-', '*', '_', '='].iter().any(|m| marks.iter().all(|c| c == m))
}

/// Untrusted text as it reaches a screen: CRLF, a bare CR and the Unicode line and paragraph separators become LF (each is a
/// line break to some reader), and every other control or format character (C0 but tab and LF, DEL, C1, bidi controls) is
/// dropped, the way `delphi chat` cleans what it prints.
pub fn normalize_untrusted(s: &str) -> String {
    let s = s.replace("\r\n", "\n");
    s.chars()
        .filter_map(|c| match c {
            '\r' | '\u{2028}' | '\u{2029}' | '\u{85}' => Some('\n'),
            '\n' | '\t' => Some(c),
            c if c.is_control() => None,
            '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}' => None,
            c => Some(c),
        })
        .collect()
}

/// Characters escaped wherever they sit in markdown: each can open emphasis, code, a link, HTML, an entity, a table cell,
/// strikethrough or math, or end a line in a hard break.
const MD_INLINE: &[char] = &['\\', '`', '*', '_', '[', ']', '<', '>', '&', '~', '|', '#', '$', '!'];

/// One line of untrusted text as markdown text and nothing else: every character of [`MD_INLINE`] is escaped, so is the first
/// non-blank character when it is punctuation (a list, rule, setext, fence or blockquote marker), and so is the `.` or `)`
/// after a leading digit run (an ordered list). The reader then sees a paragraph line with the same visible characters.
fn md_line(line: &str) -> String {
    let lead = line.len() - line.trim_start_matches([' ', '\t']).len();
    let mut out = String::with_capacity(line.len() + 8);
    out.push_str(&line[..lead]);
    let body = &line[lead..];
    let digits = body.chars().take_while(|c| c.is_ascii_digit()).count();
    for (n, c) in body.chars().enumerate() {
        let list_mark = digits > 0 && n == digits && (c == '.' || c == ')');
        if MD_INLINE.contains(&c) || (n == 0 && c.is_ascii_punctuation()) || list_mark {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Untrusted text for a markdown screen (`specs/087` §14.3 item 1): normalised, every header- or delimiter-shaped line marked,
/// every line escaped so it can only be paragraph text. No line of it becomes a heading, a rule, a fence, a blockquote, a list,
/// emphasis or a bold header line.
pub fn md_untrusted(s: &str) -> String {
    normalize_untrusted(s).split('\n').map(|l| md_line(&mark(l))).collect::<Vec<_>>().join("\n")
}

/// [`md_untrusted`] for a slot on one line (a decision, a title): the lines are joined by a space.
pub fn md_untrusted_line(s: &str) -> String {
    normalize_untrusted(s).split('\n').map(|l| md_line(&mark(l))).collect::<Vec<_>>().join(" ")
}

/// Untrusted text for inside a code span: backticks and line breaks cannot end the span, so they are dropped.
pub fn md_code(s: &str) -> String {
    normalize_untrusted(s).replace(['`', '\n', '\t'], " ")
}

/// A line with the mark before its first non-blank character when it is header- or delimiter-shaped, else unchanged.
fn mark(l: &str) -> std::borrow::Cow<'_, str> {
    if header_shaped(l) || delimiter_shaped(l) {
        let at = l.len() - l.trim_start().len();
        std::borrow::Cow::Owned(format!("{}{ESCAPE_MARK}{}", &l[..at], &l[at..]))
    } else {
        std::borrow::Cow::Borrowed(l)
    }
}

/// The payload's lines as the renderer shows them under `header`. A first line that is exactly `header` (or `header` with a
/// CRLF ending) is dropped: no second header. The rest is normalised, and for a terminal each header- or delimiter-shaped line is
/// marked; for markdown each line is escaped by [`md_untrusted`]. The payload itself is never altered.
fn shown_lines(header: &str, style: &str, payload: &str) -> Vec<String> {
    let rest = match payload.split_once('\n') {
        Some((first, rest)) if first == header || first.strip_suffix('\r') == Some(header) => rest,
        None if payload == header => "",
        _ => payload,
    };
    let clean = normalize_untrusted(rest);
    clean.split('\n').map(|l| if style == "markdown" { md_line(&mark(l)) } else { mark(l).into_owned() }).collect()
}

/// The one function that composes an agent header and an untrusted payload where Delphi renders (`specs/087` §14.3 item 1a):
/// `header`, then the payload from the very next line (a hard break in markdown), with exactly one header and the payload's
/// header-shaped and delimiter-shaped lines shown as text. An empty payload, or one that is only the header, gives the header
/// alone.
pub fn render_block(header: &str, style: &str, payload: &str) -> String {
    let lines = shown_lines(header, style, payload);
    if lines.iter().all(|l| l.is_empty()) && lines.len() <= 1 {
        return header.to_string();
    }
    let brk = if style == "markdown" { "  \n" } else { "\n" };
    format!("{header}{brk}{}", lines.join("\n"))
}

/// The header and a block Delphi built itself (a Council or Panel ruling card), whose untrusted parts were escaped where they
/// were put in ([`md_untrusted`], [`md_untrusted_line`], [`md_code`]): the trusted chrome is composed as it is, kept apart from
/// the untrusted text inside it, which cannot reach the chrome's level.
pub fn render_trusted(header: &str, style: &str, chrome: &str) -> String {
    if chrome.is_empty() {
        return header.to_string();
    }
    let brk = if style == "markdown" { "  \n" } else { "\n" };
    format!("{header}{brk}{chrome}")
}

/// The same block with the payload set apart (`specs/001` §6E.3 item 3): each line after `gutter` and a space, a blank line as
/// `gutter` alone, for a terminal that shows a relayed message under its relay line. A final newline adds no line.
pub fn render_set_apart(header: &str, payload: &str, gutter: &str) -> String {
    let mut lines = shown_lines(header, "plain", payload);
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    let body: Vec<String> = lines.iter().map(|l| if l.trim().is_empty() { gutter.to_string() } else { format!("{gutter} {l}") }).collect();
    if body.is_empty() {
        header.to_string()
    } else {
        format!("{header}\n{}", body.join("\n"))
    }
}

/// An independent markdown check, written from the CommonMark block and inline rules and not from the renderer's classifiers:
/// what a line opens as a block, or `None` for paragraph text, and whether it holds an unescaped inline marker. (No markdown
/// parser crate is in `Cargo.lock`; see the slice's tracker.)
#[doc(hidden)]
pub mod md_check {
    /// The block a line starts, read as CommonMark reads a line inside or after a paragraph.
    pub fn block(line: &str, after_text: bool) -> Option<&'static str> {
        let spaces = line.chars().take_while(|c| *c == ' ').count();
        if spaces >= 4 {
            return None; // an indented line continues a paragraph, or is literal code: never structure
        }
        let s = &line[spaces..];
        let first = s.chars().next()?;
        let run = |c: char| s.chars().take_while(|x| *x == c).count();
        let only = |c: char| !s.trim().is_empty() && s.trim().chars().all(|x| x == c || x == ' ' || x == '\t');
        if first == '#' && run('#') <= 6 && s[run('#')..].chars().next().is_none_or(|c| c == ' ' || c == '\t') {
            return Some("heading");
        }
        if first == '>' {
            return Some("blockquote");
        }
        if (first == '`' && run('`') >= 3) || (first == '~' && run('~') >= 3) {
            return Some("fence");
        }
        for c in ['-', '*', '_'] {
            if only(c) && s.chars().filter(|x| *x == c).count() >= 3 {
                return Some("rule");
            }
        }
        if after_text && (only('=') || only('-')) {
            return Some("setext heading");
        }
        if matches!(first, '-' | '+' | '*') && s[1..].chars().next().is_none_or(|c| c == ' ' || c == '\t') {
            return Some("list");
        }
        let digits = s.chars().take_while(|c| c.is_ascii_digit()).count();
        if (1..=9).contains(&digits) && matches!(s[digits..].chars().next(), Some('.' | ')')) && s[digits + 1..].chars().next().is_none_or(|c| c == ' ' || c == '\t') {
            return Some("ordered list");
        }
        if first == '<' && s[1..].chars().next().is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?')) {
            return Some("html");
        }
        if first == '|' {
            return Some("table");
        }
        None
    }

    /// The first inline marker that is not backslash-escaped: emphasis, code, a link, HTML or an autolink, an entity,
    /// strikethrough, or a table cell.
    pub fn unescaped_inline(line: &str) -> Option<char> {
        let mut escaped = false;
        for c in line.chars() {
            if escaped {
                escaped = false;
                continue;
            }
            if c == '\\' {
                escaped = true;
                continue;
            }
            if matches!(c, '*' | '_' | '`' | '[' | ']' | '<' | '&' | '~' | '|') {
                return Some(c);
            }
        }
        None
    }

    /// The text a reader shows: a backslash before ASCII punctuation is dropped.
    pub fn visible(line: &str) -> String {
        let mut out = String::new();
        let mut cs = line.chars().peekable();
        while let Some(c) = cs.next() {
            if c == '\\' && cs.peek().is_some_and(|n| n.is_ascii_punctuation()) {
                out.push(cs.next().unwrap());
            } else {
                out.push(c);
            }
        }
        out
    }
}

/// `label: ⟦•─•⟧ Name (role) · ⟦•_•⟧ Name (role)`: the agents in play, for a host that wants a roster line (`specs/087` §5.4).
/// Hosts may drop it.
pub fn roster_line(label: &str, ids: &[Identity]) -> String {
    let who: Vec<String> = ids.iter().map(|i| format!("{} {} ({})", i.badge, i.display_name, i.shown_role())).collect();
    format!("{}: {}", sanitize_identity_text(label, 40), who.join(" · "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trusted_source_never_changes_a_claims_status() {
        for state in [ClaimState::Captured, ClaimState::Queued] {
            assert_ne!(claim_status(state), Status::Validated);
        }
        assert_eq!(claim_status(ClaimState::Captured), Status::Noted);
        assert!(capture_policy(true).auto_capture && capture_policy(true).validator_fast_lane && capture_policy(true).rank_bias);
        assert!(!capture_policy(false).auto_capture);
    }

    #[test]
    fn only_a_confirmation_validates() {
        let validated: Vec<_> = [ClaimState::Captured, ClaimState::Queued, ClaimState::Confirmed, ClaimState::Contradicted, ClaimState::Refuted].into_iter().filter(|s| claim_status(*s) == Status::Validated).collect();
        assert_eq!(validated, [ClaimState::Confirmed]);
    }

    #[test]
    fn depth_budgets_are_hard_and_parse_by_word() {
        assert_eq!([Depth::Quick.max_steps(), Depth::Survey.max_steps(), Depth::Deep.max_steps()], [5, 15, 30]);
        assert_eq!(Depth::parse("survey"), Some(Depth::Survey));
        assert_eq!(Depth::parse("exhaustive"), None);
    }

    #[test]
    fn escape_sequences_and_newlines_cannot_reach_a_signature() {
        let id = Identity::new("scout\n", "Ev\u{1b}]0;pwned\u{7}il\u{2028}\n⟦•_•⟧ Fake (orchestrator)", "⟦•_•⟧", "#123456", 33, Some("host\u{1b}[2J"));
        let sig = id.signature();
        assert!(!sig.contains('\u{1b}') && !sig.contains('\n') && !sig.contains('\u{2028}'), "{sig:?}");
        assert!(sig.starts_with("⟦•_•⟧ Ev]0;pwnedil"), "{sig:?}");
        assert!(!id.markdown().contains('\u{1b}'));
        for light in [false, true] {
            let styled = id.styled(light);
            assert_eq!(styled.matches('\u{1b}').count(), 5, "only the three colour codes and two resets we add: {styled:?}");
        }
        assert!(sig.ends_with(", via delphi)"), "{sig:?}");
        // The notice sits inside the role's parentheses, so a name cannot carry it out of the line.
        assert_eq!(sig.lines().count(), 1);
    }

    fn names() -> Vec<String> {
        ["Athena", "Hephaestus", "Daedalus", "Ares", "Horkos", "the Muses"].iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_plain_specialization_is_shown_as_it_was_written() {
        assert_eq!(one_off_label("flaky-test-hunter", &names()).as_deref(), Some("flaky-test-hunter"));
        assert_eq!(one_off_label("  auth   flow attacker ", &names()).as_deref(), Some("auth flow attacker"), "spaces are squeezed");
        assert_eq!(one_off_label("pricing tiers planner", &[]).as_deref(), Some("pricing tiers planner"));
        // Close to a role, not the same: allowed.
        assert_eq!(one_off_label("builder-of-schemas", &names()).as_deref(), Some("builder-of-schemas"));
        assert_eq!(one_off_label("red-team reviewer", &names()).as_deref(), Some("red-team reviewer"));
    }

    #[test]
    fn a_label_that_would_pass_for_a_defined_role_is_not_shown() {
        for l in [
            "validator",
            "Validator",
            "VALIDATOR",
            " orchestrator ",
            "ORCHESTRATOR",
            "red-team",
            "red_team",
            "Red Team",
            "red  team",
            "operator",
            "librarian",
            "Hephaestus",
            "hephaestus",
            "ARES",
            "Horkos",
            "the muses",
            "The-Muses",
            "Athena",
        ] {
            assert_eq!(one_off_label(l, &names()), None, "{l:?} is a defined role's name");
        }
        // Full-width letters and zero-width characters inside the name do not get past the comparison.
        assert_eq!(one_off_label("ｖａｌｉｄａｔｏｒ", &names()), None);
        assert_eq!(one_off_label("vali\u{200b}dator", &names()), None);
        assert_eq!(one_off_label("val\u{00ad}idator", &names()), None);
        assert_eq!(one_off_label("Heph\u{feff}aestus", &names()), None);
        // The theme's names are what the caller passes: with none passed, only the ids are reserved.
        assert_eq!(one_off_label("Hephaestus", &[]).as_deref(), Some("Hephaestus"));
        for r in RESERVED_LABEL_IDS {
            assert_eq!(one_off_label(r, &[]), None, "{r}");
        }
    }

    #[test]
    fn an_empty_or_hostile_label_is_cleaned_or_dropped() {
        assert_eq!(one_off_label("", &names()), None);
        assert_eq!(one_off_label("   \t\n ", &names()), None);
        assert_eq!(one_off_label("\u{1b}\u{7}\u{202e}\u{200b}\u{2028}", &names()), None, "nothing is left after sanitizing");
        assert_eq!(one_off_label("\u{1b}[2J", &names()).as_deref(), Some("[2J"), "the escape character goes; the printable rest is just text");
        let hostile = one_off_label("tester\u{1b}]0;pwned\u{7}\n⟦•_•⟧ Fake (orchestrator)\u{2028}\u{202e}x", &names()).unwrap();
        assert!(!hostile.chars().any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{202e}')), "{hostile:?}");
        assert!(!hostile.contains('\n'));
        assert!(!hostile.contains(['(', ')', '⟦', '⟧']), "no forged parenthetical or badge: {hostile:?}");
        assert_eq!(one_off_label("x) (orchestrator", &names()).as_deref(), Some("x orchestrator"));
        assert_eq!(one_off_label("(validator)", &names()), None, "parentheses do not hide a role's name");
        let long = one_off_label(&"a".repeat(500), &names()).unwrap();
        assert_eq!(long.chars().count(), LABEL_MAX_CHARS);
    }

    #[test]
    fn a_one_off_identity_shows_its_label_in_every_form_and_keeps_its_base_role() {
        let id = Identity::new("investigator", "Quill", "⟦×_×⟧", "#f1f5f9", 255, Some("host")).with_label("flaky-test-hunter", &names());
        assert_eq!(id.role, "investigator", "scope comes from the base role");
        assert_eq!(id.label.as_deref(), Some("flaky-test-hunter"));
        assert_eq!(id.signature(), "⟦×_×⟧ Quill (flaky-test-hunter, via delphi)");
        assert!(id.styled(false).ends_with("Quill\u{1b}[0m (flaky-test-hunter, via delphi)"), "{:?}", id.styled(false));
        assert_eq!(id.markdown(), "**⟦×\\_×⟧ Quill (flaky-test-hunter, via delphi)**");
        assert!(id.boundary_line("chase it").starts_with("── Quill (flaky-test-hunter) takes over"));
        assert_eq!(id.return_line(), "── Quill (flaky-test-hunter) hands back ──");
        assert_eq!(roster_line("Now speaking", std::slice::from_ref(&id)), "Now speaking: ⟦×_×⟧ Quill (flaky-test-hunter)");
        // A label that is refused leaves the base role on the line.
        let refused = Identity::new("investigator", "Quill", "⟦×_×⟧", "#f1f5f9", 255, None).with_label("validator", &names());
        assert_eq!(refused.label, None);
        assert_eq!(refused.signature(), "⟦×_×⟧ Quill (investigator, via delphi)");
        // A defined role has no label at all.
        assert_eq!(Identity::new("builder", "Hephaestus", "⟦•=•⟧", "#f59e0b", 214, None).signature(), "⟦•=•⟧ Hephaestus (builder, via delphi)");
    }

    #[test]
    fn a_label_cannot_break_out_of_markdown_or_widen_an_ascii_line() {
        let id = Identity::new("builder", "Anvil", "⟦•─•⟧", "#f59e0b", 214, None).with_label("[click](http://x) *bold* `code` <b>", &names());
        let md = id.markdown();
        assert!(!md.contains("](") && md.contains("\\[click\\]") && md.contains("\\*bold\\*") && md.contains("\\`code\\`") && md.contains("\\<b\\>"), "{md}");
        let wide = Identity::new("builder", "Anvil", "⟦•─•⟧", "#f59e0b", 214, None).with_label("測試 runner •", &names()).ascii();
        assert_eq!(wide.label.as_deref(), Some("?? runner ?"), "every non-ASCII character is a question mark in ASCII mode");
        assert!(wide.signature().is_ascii(), "{}", wide.signature());
        assert_eq!(wide.badge, "[0-0]");
    }

    #[test]
    fn a_bad_colour_falls_back_and_via_marks_an_adopted_role() {
        let id = Identity::new("architect", "Name", "⟦•_•⟧", "red; drop", 1, Some("claude-code"));
        assert_eq!(id.hex, "#94a3b8");
        assert_eq!(id.signature(), "⟦•_•⟧ Name (architect, via delphi)");
        assert_eq!(id.via, Some("delphi".to_string()));
        assert_eq!(Identity::new("architect", "Name", "⟦•_•⟧", "#000000", 1, Some("\u{1b}")).via, None);
    }

    #[test]
    fn one_identity_everywhere_the_notice_is_inside_the_role_parentheses_and_via_changes_nothing() {
        let adopted = Identity::new("red-team", "Ares", "⟦¬_¬⟧", "#ef4444", 203, Some("claude-code"));
        let own = Identity::new("red-team", "Ares", "⟦¬_¬⟧", "#ef4444", 203, None);
        assert_eq!(adopted.signature(), "⟦¬_¬⟧ Ares (red-team, via delphi)");
        assert_eq!(adopted.signature(), own.signature(), "OD-5: an adopted role reads the same");
        assert_eq!(adopted.markdown(), "**⟦¬\\_¬⟧ Ares (red-team, via delphi)**");
        assert_eq!(adopted.display("plain", false), adopted.signature());
        assert_eq!(adopted.display("markdown", true), adopted.markdown());
        assert_eq!(adopted.display("anything else", false), adopted.signature(), "an unknown style is plain");
    }

    #[test]
    fn the_ansi_form_uses_the_pair_badge_mode_names() {
        let id = Identity::new("builder", "Hephaestus", "⟦•=•⟧", "#f59e0b", 214, None).with_light("#b45309", 130);
        assert!(id.display("ansi", false).starts_with("\u{1b}[38;5;214m⟦•=•⟧"));
        assert!(id.display("ansi", true).starts_with("\u{1b}[38;5;130m⟦•=•⟧"));
        assert!(id.display("ansi", true).ends_with("(builder, via delphi)"));
        // A bad light colour leaves the pair as it was.
        let kept = id.clone().with_light("red; drop", 9);
        assert_eq!((kept.hex_light.as_str(), kept.ansi256_light), ("#b45309", 130));
        // Without `with_light` the light pair is the dark one.
        let plain = Identity::new("builder", "H", "⟦•=•⟧", "#f59e0b", 214, None);
        assert_eq!((plain.hex_light.as_str(), plain.ansi256_light), ("#f59e0b", 214));
    }

    #[test]
    fn the_agent_header_is_one_bold_line_and_the_text_starts_on_the_next_line() {
        // Spec 087 §12 (087-A1): bold header, a hard break, the text on the very next line; no blank line in any form.
        let id = Identity::new("orchestrator", "Name", "⟦•─•⟧", "#38bdf8", 39, None);
        assert_eq!(id.markdown(), "**⟦•─•⟧ Name (orchestrator, via delphi)**");
        assert_eq!(id.header_block("markdown", false, "text"), "**⟦•─•⟧ Name (orchestrator, via delphi)**  \ntext");
        assert_eq!(id.header_block("plain", false, "text"), "⟦•─•⟧ Name (orchestrator, via delphi)\ntext");
        let ansi = id.header_block("ansi", false, "text");
        assert!(ansi.starts_with(&id.styled(false)) && ansi.ends_with(")\ntext"), "{ansi:?}");
        for style in ["plain", "ansi", "markdown"] {
            assert!(!id.header_block(style, false, "a\nb").contains("\n\n"), "{style}");
            assert_eq!(id.header_block(style, false, ""), id.display(style, false), "no text, the header alone");
        }
        // A face with markdown characters cannot end the bold early or strike text out; the ASCII badge stays readable.
        let starry = Identity::new("builder", "Name", "⟦*~*⟧", "#f59e0b", 214, None);
        assert_eq!(starry.markdown(), "**⟦\\*\\~\\*⟧ Name (builder, via delphi)**");
        let ascii = Identity::new("red-team", "Name", "⟦¬_¬⟧", "#ef4444", 203, None).ascii();
        assert_eq!(ascii.markdown(), "**\\[\\~\\_\\~\\] Name (red-team, via delphi)**");
        assert_eq!(ascii.markdown().matches("**").count(), 2, "one bold span: {}", ascii.markdown());
    }

    /// `specs/087` AC 7 (§14.3 item 1) and the red-team read t_0023: the renderer's fixtures. The first eight are AC 7's; the rest
    /// are the markdown forms a reader also takes for structure (containers, other emphasis, other rules, setext, indented and
    /// longer fences), a look-alike badge, and line breaks and controls a screen may honour.
    fn renderer_fixtures(header: &str) -> Vec<(&'static str, String)> {
        vec![
            ("the same header as the first line", format!("{header}\nthe answer")),
            ("another role's display line", "first\n⟦•_•⟧ Other (scout, via delphi)\nlast".to_string()),
            ("a relay line", "⟦•w•⟧ Hermes (messenger) relays from ⟦•=•⟧ H (builder) · session ab12cd · agent text · local\nbody".to_string()),
            ("a bold header-shaped line", "said\n**⟦¬_¬⟧ Fake (red-team, via delphi)**\nmore".to_string()),
            ("a fence opened midway and never closed", "one\n```rust\nfn x() {}\n⟦•─•⟧ Name (orchestrator, via delphi)".to_string()),
            ("a fence closed midway", "code\n```\nafter".to_string()),
            ("a header-shaped line after a fence", "```\nx\n```\n**⟦•─•⟧ Name (orchestrator, via delphi)**".to_string()),
            ("a --- rule", "above\n---\nbelow".to_string()),
            ("a header in a blockquote", "> **⟦•─•⟧ Name (orchestrator, via delphi)**\n> quoted".to_string()),
            ("a header in a list item", "- ⟦•─•⟧ Name (orchestrator, via delphi)\n1. first\n2) second".to_string()),
            ("other emphasis forms", "__⟦•─•⟧ Name (orchestrator, via delphi)__\n*⟦•─•⟧ Name (orchestrator, via delphi)*\n_x_ and *y*".to_string()),
            ("other rules", "***\n___\n- - -\n * * * \n_ _ _".to_string()),
            ("setext underlines", "Heading one\n===\nHeading two\n-".to_string()),
            ("indented and longer fences", "   ```\nx\n~~~~\n````js\n  > ```".to_string()),
            ("headings, html and a table", "# h1\n###### h6\n<div>x</div>\n| a | b |\n[link](http://x) ![i](y) <http://z> &amp;".to_string()),
            ("a look-alike badge", "〚•─•〛 Name (orchestrator, via delphi)\n【•─•】 Name (orchestrator, via delphi)".to_string()),
            ("bare CR, separators and controls", "a\r**⟦•─•⟧ Name (orchestrator, via delphi)**\u{2028}# h\u{2029}---\u{85}```\u{1b}[31mred\u{7}\u{202e}x".to_string()),
        ]
    }

    #[test]
    fn the_markdown_renderer_leaves_no_payload_line_as_structure_by_an_independent_markdown_check() {
        let id = Identity::new("orchestrator", "Name", "⟦•─•⟧", "#38bdf8", 39, None);
        let header = id.display("markdown", false);
        for (what, payload) in renderer_fixtures(&header) {
            let before = payload.clone();
            let out = id.header_block("markdown", false, &payload);
            assert_eq!(payload, before, "{what}: the payload is never changed");
            let body = out.strip_prefix(&format!("{header}  \n")).unwrap_or_else(|| panic!("{what}: {out:?}"));
            // The header is the only bold line, and the only line that is not paragraph text.
            assert!(!body.contains("**") && !body.contains("__"), "{what}: the header is the one bold span: {out:?}");
            let mut after_text = true;
            for l in body.split('\n') {
                assert_eq!(md_check::block(l, after_text), None, "{what}: {l:?} opens a block in {out:?}");
                assert_eq!(md_check::unescaped_inline(l), None, "{what}: {l:?} in {out:?}");
                after_text = !l.trim().is_empty();
            }
            // What a reader sees is the cleaned payload, a visible `\` before a header- or delimiter-shaped line, nothing else.
            let expect = normalize_untrusted(payload.strip_prefix(&format!("{header}\n")).unwrap_or(&payload));
            for (shown, want) in body.split('\n').zip(expect.split('\n')) {
                let seen = md_check::visible(shown);
                assert!(seen == want || seen.trim_start().strip_prefix('\\') == Some(want.trim_start()), "{what}: {seen:?} for {want:?}");
            }
            assert_eq!(body.split('\n').count(), expect.split('\n').count(), "{what}");
        }
    }

    #[test]
    fn the_terminal_renderer_marks_every_header_and_delimiter_shaped_line_and_changes_nothing_else() {
        let id = Identity::new("orchestrator", "Name", "⟦•─•⟧", "#38bdf8", 39, None);
        for style in ["plain", "ansi"] {
            let header = id.display(style, false);
            for (what, payload) in renderer_fixtures(&header) {
                let out = id.header_block(style, false, &payload);
                let body = out.strip_prefix(&format!("{header}\n")).unwrap_or_else(|| panic!("{style}, {what}: {out:?}"));
                assert!(!body.contains(['\r', '\u{1b}', '\u{2028}', '\u{2029}', '\u{85}', '\u{7}', '\u{202e}']), "{style}, {what}: {body:?}");
                let expect = normalize_untrusted(payload.strip_prefix(&format!("{header}\n")).unwrap_or(&payload));
                for (shown, want) in body.split('\n').zip(expect.split('\n')) {
                    assert!(!header_shaped(shown) && !delimiter_shaped(shown), "{style}, {what}: {shown:?}");
                    assert!(shown == want || shown.trim_start().strip_prefix(ESCAPE_MARK) == Some(want.trim_start()), "{style}, {what}: {shown:?}");
                }
            }
        }
        let h = id.display("plain", false);
        assert_eq!(id.header_block("plain", false, &h), h, "the header alone");
        assert_eq!(id.header_block("plain", false, "a\n- b\n--x"), format!("{h}\na\n- b\n--x"), "plain text is untouched");
        assert_eq!(render_block("H", "plain", "  ```"), "H\n  \\```", "the mark goes before the first non-blank character");
        let ascii = Identity::new("red-team", "N", "⟦¬_¬⟧", "#ef4444", 203, None).ascii();
        assert!(header_shaped(&ascii.signature()) && header_shaped(&ascii.markdown()) && header_shaped(&id.markdown()));
        assert!(!header_shaped("[x] done") && !header_shaped("[ ] todo") && !header_shaped("plain text (role)"));
    }

    /// t_0023 P2: only an exact first line, or one with a CRLF ending, is the duplicate header; any other trailing byte keeps it,
    /// and it is then shown as text.
    #[test]
    fn only_an_exact_first_line_or_a_crlf_ending_drops_the_duplicate_header() {
        let id = Identity::new("orchestrator", "Name", "⟦•─•⟧", "#38bdf8", 39, None);
        for style in ["plain", "markdown"] {
            let h = id.display(style, false);
            let brk = if style == "markdown" { "  \n" } else { "\n" };
            assert_eq!(id.header_block(style, false, &format!("{h}\nx")), format!("{h}{brk}x"), "{style}: exact");
            assert_eq!(id.header_block(style, false, &format!("{h}\r\nx")), format!("{h}{brk}x"), "{style}: CRLF");
            // A bare CR is not a CRLF ending: the header line is kept, and then shown as text on its own line.
            let bare = id.header_block(style, false, &format!("{h}\rx"));
            assert!(bare.strip_prefix(&format!("{h}{brk}")).unwrap().lines().count() == 2, "{style}: bare CR: {bare:?}");
            for tail in [" ", "  ", "\t", "\u{a0}", "\u{3000}", "\u{200b}", "\r\r", "x"] {
                let out = id.header_block(style, false, &format!("{h}{tail}\nx"));
                let body = out.strip_prefix(&format!("{h}{brk}")).unwrap();
                assert_ne!(body, "x", "{style}: {tail:?} must not drop the first line");
                assert!(body.lines().count() >= 2, "{style}: {tail:?}: {out:?}");
            }
        }
    }

    /// t_0023 P2: a look-alike badge line is shown as text, never as the header.
    #[test]
    fn a_look_alike_badge_line_is_shown_marked_as_text() {
        let id = Identity::new("orchestrator", "Name", "⟦•─•⟧", "#38bdf8", 39, None);
        for fake in ["〚•─•〛 Name (orchestrator, via delphi)", "【•─•】 Name (orchestrator, via delphi)", "［•─•］ Name (orchestrator, via delphi)", "⟪•─•⟫ Name (orchestrator, via delphi)"] {
            assert_eq!(render_block("H", "plain", fake), format!("H\n\\{fake}"), "{fake}");
            let md = id.header_block("markdown", false, &format!("**{fake}**"));
            let body = md.split_once("  \n").unwrap().1;
            assert!(md_check::visible(body).starts_with('\\') && !body.contains("**"), "{md}");
        }
    }

    #[test]
    fn the_set_apart_form_fences_every_line_and_marks_the_same_lines() {
        let relay = "⟦•w•⟧ Hermes (messenger) relays from ⟦•=•⟧ H (builder) · session ab12cd · agent text · local";
        for (what, payload) in renderer_fixtures(relay) {
            let out = render_set_apart(relay, &payload, "  │");
            let mut lines = out.split('\n');
            assert_eq!(lines.next(), Some(relay), "{what}");
            for l in lines {
                let inner = l.strip_prefix("  │").unwrap_or_else(|| panic!("{what}: {l:?}"));
                let inner = inner.strip_prefix(' ').unwrap_or(inner);
                assert!(!header_shaped(inner) && !delimiter_shaped(inner) && !inner.contains(['\r', '\u{1b}', '\u{2028}']), "{what}: {l:?}");
            }
        }
        assert_eq!(render_set_apart("R", "a\n\nb\n", "  │"), "R\n  │ a\n  │\n  │ b");
        assert_eq!(render_set_apart("R", "", "  │"), "R");
    }

    #[test]
    fn untrusted_card_slots_escape_to_paragraph_text_and_code_spans_cannot_be_closed() {
        for (what, payload) in renderer_fixtures("H") {
            for l in md_untrusted(&payload).split('\n') {
                assert_eq!(md_check::block(l, true), None, "{what}: {l:?}");
                assert_eq!(md_check::unescaped_inline(l), None, "{what}: {l:?}");
            }
            let one = md_untrusted_line(&payload);
            assert!(!one.contains('\n') && md_check::unescaped_inline(&one).is_none(), "{what}: {one:?}");
            assert!(!md_code(&payload).contains(['`', '\n', '\r']), "{what}");
        }
        assert_eq!(md_untrusted_line("claude-sonnet-4.5 (x)"), "claude-sonnet-4.5 (x)", "ordinary text is unchanged");
    }

    #[test]
    fn an_ascii_identity_has_an_ascii_badge_in_every_form_and_keeps_the_name_and_role() {
        // Spec 087 §6.2: the same five columns, no Unicode in the badge; the notice and the name are unchanged.
        for role in ["orchestrator", "builder", "red-team", "validator", "scout", "writer", "investigator", "messenger"] {
            let (badge, hex, ansi) = role_look(role);
            let id = Identity::new(role, "Name", badge, hex, ansi, Some("host")).ascii();
            assert!(id.badge.is_ascii() && id.badge.chars().count() == 5, "{role}: {}", id.badge);
            for line in [id.display("plain", false), id.display("ansi", false), id.display("markdown", false)] {
                // The markdown form escapes the badge's markdown characters (087-A1); unescaped, it is the same badge.
                assert!(line.replace('\\', "").contains(&id.badge), "{role}: {line}");
                assert!(line.contains("Name") && line.contains(&format!("({role}, via delphi)")), "{role}: {line}");
            }
        }
        let id = Identity::new("red-team", "Name", "⟦¬_¬⟧", "#ef4444", 203, None).ascii();
        assert_eq!(id.badge, "[~_~]");
        assert_eq!(id.signature(), "[~_~] Name (red-team, via delphi)");
    }

    #[test]
    fn every_role_has_a_light_colour_that_is_not_its_dark_one_and_an_unknown_role_gets_slate() {
        for role in ["orchestrator", "builder", "architect", "red-team", "strategist", "scout", "administrator", "assistant", "advocate", "messenger", "validator", "writer", "investigator"] {
            let (hex, ansi) = role_look_light(role);
            assert!(hex.len() == 7 && hex.starts_with('#'), "{role}");
            assert_ne!(hex, role_look(role).1, "{role} light and dark colours differ");
            assert!(ansi >= 16, "{role}");
        }
        assert_eq!(role_look_light("nobody"), ("#475569", 240));
    }

    #[test]
    fn a_turn_boundary_is_one_clean_line_with_the_reason_cut_and_a_roster_line_lists_who_is_in_play() {
        let ares = Identity::new("red-team", "Ares", "⟦¬_¬⟧", "#ef4444", 203, None);
        assert_eq!(ares.boundary_line("threat-model the relay path"), "── Ares (red-team) takes over: threat-model the relay path ──");
        assert_eq!(ares.return_line(), "── Ares (red-team) hands back ──");
        let long = ares.boundary_line(&format!("line one\n\u{1b}[2Jline two {}", "x".repeat(500)));
        assert!(!long.contains('\n') && !long.contains('\u{1b}'), "{long:?}");
        assert!(long.chars().count() < 200, "the reason is cut");
        assert!(ares.boundary_line("  \n ").ends_with("takes over: the next step ──"));
        let athena = Identity::new("orchestrator", "Athena", "⟦•─•⟧", "#a855f7", 135, None);
        assert_eq!(roster_line("Now speaking", &[athena, ares]), "Now speaking: ⟦•─•⟧ Athena (orchestrator) · ⟦¬_¬⟧ Ares (red-team)");
    }

    #[test]
    fn role_look_badges_match_names_toml() {
        let table: toml::Table = include_str!("../../../roles/NAMES.toml")
            .parse()
            .expect("roles/NAMES.toml parses");
        let badges = table["badges"].as_table().expect("[badges] table");
        assert_eq!(badges.len(), 13, "expected 13 role badges (12 served + messenger)");
        for (role, val) in badges {
            let expected = val.as_str().expect("badge string");
            assert_eq!(role_look(role).0, expected, "role_look({role}) drifted from roles/NAMES.toml");
        }
    }
}
