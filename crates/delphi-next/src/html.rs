//! HTML to plain text for `capture` (CAP-1).
//!
//! Scripts, styles, comments, templates, and MathML duplicate annotations (`annotation`, `annotation-xml` inside `math`) are
//! skipped. Table cells in a row are joined onto one line with ` | ` so rows can be quoted and recognised by CAP-6. Images are
//! kept as `[image: alt]` or `[image]`.

/// Convert HTML into normalised plain text suitable for capture storage and quote checking.
pub fn html_text(html: &str) -> String {
    let mut out = String::new();
    let mut tables: Vec<TableState> = Vec::new();
    let mut math_depth: usize = 0;
    let mut rest = html;

    while let Some(start) = rest.find('<') {
        push_text(&mut out, &mut tables, &rest[..start], math_depth > 0);
        rest = &rest[start..];
        if rest.starts_with("<!--") {
            rest = rest.find("-->").map_or("", |end| &rest[end + 3..]);
            continue;
        }
        let Some(end) = find_tag_end(rest) else {
            push_text(&mut out, &mut tables, rest, math_depth > 0);
            rest = "";
            break;
        };
        let tag = rest[1..end].trim();
        let closing = tag.starts_with('/');
        let self_closing = !closing && tag.ends_with('/');
        let name = tag.trim_start_matches('/').split(|c: char| c.is_ascii_whitespace() || c == '/').next().unwrap_or("");
        let local = name.rsplit_once(':').map_or(name, |(_, l)| l);
        let after_open = &rest[end + 1..];

        if !closing && !self_closing && is_hidden(local) {
            rest = skip_until_close(after_open, name);
            continue;
        }

        if local.eq_ignore_ascii_case("math") {
            if closing {
                math_depth = math_depth.saturating_sub(1);
            } else if !self_closing {
                math_depth += 1;
            }
            rest = after_open;
            continue;
        }

        if math_depth > 0 && !closing && !self_closing {
            if local.eq_ignore_ascii_case("annotation") {
                rest = skip_until_close(after_open, name);
                continue;
            }
            if local.eq_ignore_ascii_case("annotation-xml") {
                rest = skip_balanced(after_open, "annotation-xml");
                continue;
            }
        }

        if !closing && local.eq_ignore_ascii_case("img") {
            let placeholder = match html_attr(tag, "alt") {
                Some(raw) => {
                    let alt = normalise_inline(&decode_entities(&raw));
                    if alt.is_empty() {
                        " [image] ".to_string()
                    } else {
                        format!(" [image: {alt}] ")
                    }
                }
                None => " [image] ".to_string(),
            };
            push_raw(&mut out, &mut tables, &placeholder);
            rest = after_open;
            continue;
        }

        if local.eq_ignore_ascii_case("table") {
            if closing {
                if let Some(mut table) = tables.pop() {
                    if let Some(row) = table.row.take() {
                        flush_row(row, &mut out, &mut tables);
                    }
                }
                push_break(&mut out, &mut tables);
            } else if !self_closing {
                push_break(&mut out, &mut tables);
                tables.push(TableState { row: None });
            }
            rest = after_open;
            continue;
        }

        if local.eq_ignore_ascii_case("tr") {
            if closing {
                if let Some(row) = tables.last_mut().and_then(|t| t.row.take()) {
                    flush_row(row, &mut out, &mut tables);
                }
            } else if !self_closing {
                if tables.is_empty() {
                    tables.push(TableState { row: None });
                }
                if let Some(prev) = tables.last_mut().and_then(|t| t.row.take()) {
                    flush_row(prev, &mut out, &mut tables);
                }
                if let Some(table) = tables.last_mut() {
                    table.row = Some(RowState { cells: Vec::new(), current: None });
                }
            }
            rest = after_open;
            continue;
        }

        if local.eq_ignore_ascii_case("td") || local.eq_ignore_ascii_case("th") {
            if let Some(row) = tables.last_mut().and_then(|t| t.row.as_mut()) {
                if closing {
                    row.finish_cell();
                } else {
                    row.finish_cell();
                    if !self_closing {
                        row.current = Some(String::new());
                    } else {
                        row.cells.push(String::new());
                    }
                }
                rest = after_open;
                continue;
            }
        }

        if is_block(local) {
            push_break(&mut out, &mut tables);
        }
        rest = after_open;
    }

    push_text(&mut out, &mut tables, rest, math_depth > 0);
    while let Some(mut table) = tables.pop() {
        if let Some(row) = table.row.take() {
            flush_row(row, &mut out, &mut tables);
        }
    }

    let mut joined = out.lines().map(normalise_inline).collect::<Vec<_>>().join("\n");
    while joined.contains("\n\n\n") {
        joined = joined.replace("\n\n\n", "\n\n");
    }
    let trimmed = joined.trim();
    if trimmed.is_empty() {
        "\n".to_string()
    } else {
        format!("{trimmed}\n")
    }
}

struct TableState {
    row: Option<RowState>,
}

struct RowState {
    cells: Vec<String>,
    current: Option<String>,
}

impl RowState {
    fn finish_cell(&mut self) {
        if let Some(cell) = self.current.take() {
            self.cells.push(cell);
        }
    }
}

fn is_hidden(local: &str) -> bool {
    ["head", "script", "style", "noscript", "template"].iter().any(|h| local.eq_ignore_ascii_case(h))
}

fn is_block(local: &str) -> bool {
    ["p", "br", "div", "li", "h1", "h2", "h3", "h4", "h5", "h6", "tr", "section", "article", "main", "blockquote", "pre", "table", "ul", "ol", "hr"]
        .iter()
        .any(|b| local.eq_ignore_ascii_case(b))
}

fn normalise_inline(s: &str) -> String {
    crate::numbers::one_line(s)
}

fn current_cell_mut(tables: &mut [TableState]) -> Option<&mut String> {
    tables.last_mut()?.row.as_mut()?.current.as_mut()
}

fn in_table_outside_cell(tables: &[TableState]) -> bool {
    !tables.is_empty() && tables.last().and_then(|t| t.row.as_ref()).is_none_or(|r| r.current.is_none())
}

fn push_raw(out: &mut String, tables: &mut [TableState], text: &str) {
    if let Some(cell) = current_cell_mut(tables) {
        cell.push_str(text);
    } else if !in_table_outside_cell(tables) || !text.trim().is_empty() {
        out.push_str(text);
    }
}

fn push_break(out: &mut String, tables: &mut [TableState]) {
    if let Some(cell) = current_cell_mut(tables) {
        if !cell.ends_with('\n') && !cell.is_empty() {
            cell.push('\n');
        }
    } else if !in_table_outside_cell(tables) {
        out.push('\n');
    }
}

fn push_text(out: &mut String, tables: &mut [TableState], raw: &str, in_math: bool) {
    if raw.is_empty() {
        return;
    }
    if in_table_outside_cell(tables) && raw.trim().is_empty() {
        return;
    }
    // A zero-width space is an invisible line-break hint: left in, it splits a word that reads as whole.
    let decoded = decode_entities(raw).replace('\u{200b}', "");
    let text = if in_math {
        // Strip invisible MathML operators (function application, invisible times/separator/plus)
        // and collapse raw newlines inside pretty-printed math so inline expressions stay on one line.
        decoded
            .chars()
            .filter(|c| !matches!(c, '\u{2061}'..='\u{2064}'))
            .map(|c| if matches!(c, '\n' | '\r') { ' ' } else { c })
            .collect()
    } else {
        decoded
    };
    push_raw(out, tables, &text);
}

/// A cell longer than this is page layout, not data: old sites hold whole articles in table cells.
const LAYOUT_CELL_BYTES: usize = 600;

fn flush_row(mut row: RowState, out: &mut String, tables: &mut [TableState]) {
    row.finish_cell();
    let flat: Vec<String> = row.cells.iter().map(|c| normalise_inline(c)).collect();
    if flat.iter().all(|c| c.is_empty()) {
        return;
    }
    let block = if flat.len() == 1 || flat.iter().any(|c| c.len() > LAYOUT_CELL_BYTES) {
        // Its paragraphs stay on their own lines.
        row.cells.join("\n")
    } else {
        format!("| {} |", flat.join(" | "))
    };
    let target = match current_cell_mut(tables) {
        Some(parent_cell) => parent_cell,
        None => out,
    };
    if !target.is_empty() && !target.ends_with('\n') {
        target.push('\n');
    }
    target.push_str(&block);
    target.push('\n');
}

/// Find the closing `>` of a tag starting at index 0 (`<`), respecting quoted attribute values,
/// with fallback to raw `>` if a quote is unclosed so hostile HTML cannot swallow the document.
pub(crate) fn find_tag_end(rest: &str) -> Option<usize> {
    let bytes = rest.as_bytes();
    let mut quote: Option<u8> = None;
    for (i, &b) in bytes.iter().enumerate().skip(1) {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(i),
            None => {}
        }
    }
    rest.find('>')
}

fn find_ascii_case_insensitive(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|window| window.eq_ignore_ascii_case(needle))
}

pub(crate) fn skip_until_close<'a>(after_open: &'a str, name: &str) -> &'a str {
    let close = format!("</{name}");
    let mut cursor = after_open;
    while let Some(pos) = find_ascii_case_insensitive(cursor.as_bytes(), close.as_bytes()) {
        let after_name = &cursor[pos + close.len()..];
        if after_name.starts_with(|c: char| c == '>' || c.is_ascii_whitespace()) {
            return after_name.find('>').map_or("", |gt| &after_name[gt + 1..]);
        }
        cursor = &cursor[pos + close.len()..];
    }
    ""
}

/// Skip a potentially nested XML/HTML element by its local name (e.g. `annotation-xml`).
fn skip_balanced<'a>(after_open: &'a str, target_local: &str) -> &'a str {
    let mut depth: usize = 1;
    let mut rest = after_open;
    while let Some(start) = rest.find('<') {
        rest = &rest[start..];
        if rest.starts_with("<!--") {
            rest = rest.find("-->").map_or("", |end| &rest[end + 3..]);
            continue;
        }
        let Some(end) = find_tag_end(rest) else {
            return "";
        };
        let tag = rest[1..end].trim();
        let closing = tag.starts_with('/');
        let self_closing = !closing && tag.ends_with('/');
        let name = tag.trim_start_matches('/').split(|c: char| c.is_ascii_whitespace() || c == '/').next().unwrap_or("");
        let local = name.rsplit_once(':').map_or(name, |(_, l)| l);
        rest = &rest[end + 1..];
        if local.eq_ignore_ascii_case(target_local) {
            if closing {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return rest;
                }
            } else if !self_closing {
                depth += 1;
            }
        }
    }
    ""
}

/// Extract an attribute's raw value from the inside of a start tag (`tag` excludes `<` and `>`).
pub(crate) fn html_attr(tag: &str, wanted: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let mut i = tag.find(|c: char| c.is_ascii_whitespace()).unwrap_or(tag.len());
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'=' && bytes[i] != b'/' {
            i += 1;
        }
        if i == name_start {
            break;
        }
        let attr_name = &tag[name_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let value = if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                i += 1;
                let vs = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                let val = &tag[vs..i];
                if i < bytes.len() {
                    i += 1;
                }
                val
            } else {
                let vs = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
                &tag[vs..i]
            }
        } else {
            ""
        };
        if attr_name.eq_ignore_ascii_case(wanted) {
            return Some(value.to_string());
        }
    }
    None
}

/// Single-pass HTML entity decoder (named + numeric decimal/hex entities, no double-decoding).
pub(crate) fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        // Bytes, not a slice: the twelfth byte can fall inside a character.
        let Some(end) = rest.bytes().take(12).position(|b| b == b';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..end];
        let decoded = match ent {
            // Kept inside a number, where it parts thousands (CHK-6).
            "nbsp" if out.ends_with(|c: char| c.is_ascii_digit()) && rest[end + 1..].starts_with(|c: char| c.is_ascii_digit()) => Some("\u{a0}".to_string()),
            "nbsp" => Some(" ".to_string()),
            "thinsp" => Some("\u{2009}".to_string()),
            "amp" => Some("&".to_string()),
            "lt" => Some("<".to_string()),
            "gt" => Some(">".to_string()),
            "quot" => Some("\"".to_string()),
            "apos" => Some("'".to_string()),
            "rsquo" => Some("’".to_string()),
            "lsquo" => Some("‘".to_string()),
            "ldquo" => Some("“".to_string()),
            "rdquo" => Some("”".to_string()),
            "ndash" => Some("–".to_string()),
            "mdash" => Some("—".to_string()),
            "minus" => Some("−".to_string()),
            "times" => Some("×".to_string()),
            "plusmn" => Some("±".to_string()),
            "le" => Some("≤".to_string()),
            "ge" => Some("≥".to_string()),
            "ne" => Some("≠".to_string()),
            "hellip" => Some("…".to_string()),
            e if e.starts_with("#x") || e.starts_with("#X") => u32::from_str_radix(&e[2..], 16).ok().and_then(char::from_u32).map(|c| c.to_string()),
            e if e.starts_with('#') => e[1..].parse::<u32>().ok().and_then(char::from_u32).map(|c| c.to_string()),
            _ => None,
        };
        match decoded {
            Some(rep) => {
                out.push_str(&rep);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cap_1_math_annotations_are_dropped_inside_math_only() {
        let arxiv = r#"<article class="ltx_document">
<p class="ltx_p">Our algorithm runs in
<math id="S1.p1.m1" class="ltx_Math" alttext="O(n \log n)" display="inline">
  <semantics>
    <mrow><mi>O</mi><mo>&#x2062;</mo><mrow><mo stretchy="false">(</mo><mi>n</mi><mo> </mo><mi>log</mi><mo>&#x2061;</mo><mo> </mo><mi>n</mi><mo stretchy="false">)</mo></mrow></mrow>
    <annotation encoding="application/x-tex">O(n \log n)</annotation>
    <annotation-xml encoding="MathML-Content"><apply><times/><ci>O</ci><ci>n</ci></apply></annotation-xml>
  </semantics>
</math>
time on inputs of size
<math alttext="n > 0"><semantics><mrow><mi>n</mi><mo>&gt;</mo><mn>0</mn></mrow><annotation encoding="application/x-tex">n &gt; 0</annotation></semantics></math>.</p>
<p>Outside math <annotation>this text stays</annotation>.</p>
</article>"#;
        let text = html_text(arxiv);
        assert!(text.contains("O(n log n)"), "{text}");
        assert!(!text.contains("\\log"), "TeX annotation leaked: {text}");
        assert!(!text.contains("O n"), "MathML-Content annotation-xml leaked: {text}");
        assert!(text.contains("n>0"), "quoted > in alttext must not break math tag: {text}");
        assert_eq!(text.matches("O(n log n)").count(), 1, "math must appear once: {text}");
        assert!(text.contains("Outside math this text stays."), "annotation outside math stays: {text}");
    }

    #[test]
    fn cap_1_nested_annotation_xml_and_namespaced_math_are_dropped() {
        let html = "<p>Value <mml:math><mml:semantics><mml:mrow><mml:mi>x</mml:mi><mml:mo>=</mo><mml:mn>7</mml:mn></mml:mrow><mml:annotation encoding=\"application/x-tex\">x=7</mml:annotation><mml:annotation-xml><mml:annotation-xml>inner</mml:annotation-xml>outer</mml:annotation-xml></mml:semantics></mml:math> holds.</p>";
        let text = html_text(html);
        assert_eq!(text, "Value x=7 holds.\n");
        assert_eq!(html_text("<p>12&nbsp;345, 12&thinsp;345 and 12&#8239;345 of&nbsp;7 a&nbsp;8</p>"), "12\u{a0}345, 12\u{2009}345 and 12\u{202f}345 of 7 a 8\n");
        assert_eq!(html_text("<p>up to 100\u{200b}K&#8203; tokens</p>"), "up to 100K tokens\n");
    }

    #[test]
    fn cap_1_a_layout_table_keeps_its_paragraphs_and_an_ampersand_by_an_accent_is_safe() {
        let para = "The harbour wall was measured again that winter, and the gauge agreed with the earlier reading to the minute.";
        let page = format!("<table><tr><td>Menu</td><td><p>{0}</p><p>{0}</p><p>{0}</p><p>{0}</p><p>{0}</p><p>{0}</p></td></tr></table>", para);
        assert_eq!(html_text(&page).lines().filter(|l| *l == para).count(), 6);
        // The twelfth byte after `&` falls inside a two-byte letter at one of these lengths.
        for n in 0..14 {
            let text = format!("Caf\u{e9} & {}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}", "x".repeat(n));
            assert_eq!(decode_entities(&text), text);
        }
        assert_eq!(decode_entities("a &lt; b &#233; &unknown; &"), "a < b \u{e9} &unknown; &");
    }

    #[test]
    fn cap_1_table_cells_of_a_row_join_on_one_line_and_images_keep_alt_text() {
        let html = r#"<table>
  <thead>
    <tr>
      <th>Model</th>
      <th>Accuracy</th>
      <th>Latency</th>
    </tr>
  </thead>
  <tbody>
    <tr>
      <td><p>Baseline</p></td>
      <td>81.2%</td>
      <td>42 ms</td>
    </tr>
    <tr>
      <td>Ours</td>
      <td>91.4%</td>
      <td>18 ms</td>
    </tr>
  </tbody>
</table>
<figure>
  <img src="fig1.png" data-alt="ignore" alt="Throughput &amp; latency curve">
  <img src="fig2.png" alt="">
  <img src="fig3.png">
</figure>"#;
        let text = html_text(html);
        assert!(text.contains("| Model | Accuracy | Latency |\n| Baseline | 81.2% | 42 ms |\n| Ours | 91.4% | 18 ms |"), "{text}");
        assert!(text.contains("[image: Throughput & latency curve]"), "{text}");
        assert_eq!(text.matches("[image]").count(), 2, "{text}");
        assert!(!text.contains("ignore"), "data-alt must not match alt: {text}");
    }
}
