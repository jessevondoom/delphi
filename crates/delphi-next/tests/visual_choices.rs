//! Contract tests for Visual Choices on the Decisions page (REV-7 Checks 14–16).

mod ports;

use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Minimal valid 1×1 PNG bytes.
const PNG_BYTES: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A,
    0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R',
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
    0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53, 0xDE,
    0x00, 0x00, 0x00, 0x00, b'I', b'E', b'N', b'D',
    0xAE, 0x42, 0x60, 0x82,
];

/// Alternate valid PNG bytes (different hash).
const PNG_BYTES_2: &[u8] = &[
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A,
    0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D', b'R',
    0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x02,
    0x08, 0x02, 0x00, 0x00, 0x00, 0xFD, 0xD4, 0x9A, 0x73,
    0x00, 0x00, 0x00, 0x00, b'I', b'E', b'N', b'D',
    0xAE, 0x42, 0x60, 0x82,
];

/// Minimal valid JPEG magic header bytes.
const JPEG_BYTES: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00, 0x01];

/// Minimal valid WebP magic header bytes.
const WEBP_BYTES: &[u8] = &[
    b'R', b'I', b'F', b'F', 0x04, 0x00, 0x00, 0x00,
    b'W', b'E', b'B', b'P',
];

const SVG_BYTES: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="blue"/></svg>"#;

struct World {
    _t: tempfile::TempDir,
    base: PathBuf,
    home: PathBuf,
    proj: PathBuf,
    section: PathBuf,
    id: String,
}

impl World {
    fn new() -> World {
        let t = tempfile::tempdir().unwrap();
        let base = t.path().canonicalize().unwrap();
        Self::at_base(t, base, "harbour")
    }

    fn new_under_hidden_ancestor() -> World {
        let t = tempfile::tempdir().unwrap();
        let base = t.path().canonicalize().unwrap();
        Self::at_base(t, base, ".hidden-ancestor/harbour")
    }

    fn at_base(t: tempfile::TempDir, base: PathBuf, proj_rel: &str) -> World {
        let (home, proj) = (base.join("home"), base.join(proj_rel));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&proj).unwrap();
        let mut w = World { _t: t, base, home, proj, section: PathBuf::new(), id: String::new() };
        w.id = w.json(&["project", "start", "--name", "Harbour"])["id"].as_str().unwrap().into();
        w.section = w.home.join("library/projects").join(&w.id);
        ports::own(&w.home.join("library"), &w.id);
        w
    }

    fn write_proj(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let p = self.proj.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&p, bytes).unwrap();
        p
    }

    fn write_reviews(&self, rel: &str, bytes: &[u8]) -> PathBuf {
        let p = self.section.join("reviews").join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&p, bytes).unwrap();
        p
    }

    fn put(&self, name: &str, text: &str) {
        self.write_proj(name, text.as_bytes());
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_delphi"))
            .current_dir(&self.proj)
            .env("HOME", "/nonexistent-delphi-home")
            .env("DELPHI_NEXT_HOME", &self.home)
            .env_remove("XDG_CONFIG_HOME")
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        (String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr), o.status.code().unwrap())
    }

    fn ok(&self, args: &[&str]) -> String {
        let (out, code) = self.run(args);
        assert_eq!(code, 0, "{args:?}: {out}");
        out
    }

    fn refused_exit1(&self, args: &[&str], says: &str) {
        let before = self.open();
        let (out, code) = self.run(args);
        assert_eq!(code, 1, "expected exit 1 for {args:?}, got {code}: {out}");
        assert!(out.contains(says), "expected {says:?} in output for {args:?}: {out}");
        assert_eq!(self.open(), before, "open.md must not change on refusal for {args:?}");
    }

    fn json(&self, args: &[&str]) -> Value {
        serde_json::from_str(&self.ok(&[args, &["--json"]].concat())).unwrap()
    }

    fn open(&self) -> String {
        std::fs::read_to_string(self.section.join("open.md")).unwrap_or_default()
    }

    fn dashboard(&self) -> String {
        let path = self.section.join("reviews/index.html");
        std::fs::read_to_string(path).unwrap_or_default()
    }
}

fn base_q(images: Value) -> Value {
    json!({
        "title": "Button style",
        "question": "Which button style should we ship?",
        "why": "We need contrast in both themes.",
        "answers": [
            {"say": "Option A", "means": "Rounded border."},
            {"say": "Option B", "means": "Solid fill."}
        ],
        "images": images
    })
}

fn extract_asks(html: &str) -> Vec<Value> {
    let marker = "A=";
    let at = html.find(marker).expect("dashboard embeds A=");
    let rest = &html[at + marker.len()..];
    let mut de = serde_json::Deserializer::from_str(rest).into_iter::<Value>();
    de.next().unwrap().unwrap().as_array().unwrap().clone()
}

#[test]
fn rev_7_check_14_open_add_ask_refuses_invalid_images_exit_1() {
    let w = World::new();
    w.write_proj("ok.png", PNG_BYTES);
    w.write_proj("fake.jpg", PNG_BYTES);
    w.write_proj("doc.svg", SVG_BYTES);
    w.write_proj("doctype.svg", br#"<!doctype svg><svg xmlns="http://www.w3.org/2000/svg"/>"#);
    w.write_proj("entity.svg", br#"<svg xmlns="http://www.w3.org/2000/svg"><!ENTITY a "b"></svg>"#);
    w.write_proj("bad.svg", br#"<html><body>nope</body></html>"#);
    w.write_proj(".hidden/pic.png", PNG_BYTES);
    w.write_proj("keys/server.key", PNG_BYTES);
    w.write_proj("readme.txt", b"not an image");
    let outside = w.base.join("outside.png");
    std::fs::write(&outside, PNG_BYTES).unwrap();

    let cases: Vec<(&str, Value, &str)> = vec![
        ("unknown key", base_q(json!([{"path": "ok.png", "alt": "ok", "extra": 1}])), "unknown key"),
        ("empty alt", base_q(json!([{"path": "ok.png", "alt": "   "}])), "alt"),
        ("bad variant", base_q(json!([{"path": "ok.png", "alt": "ok", "variant": "sepia"}])), "variant"),
        ("http scheme", base_q(json!([{"path": "  HTTP://example.com/a.png", "alt": "ok"}])), "URI scheme"),
        ("https scheme", base_q(json!([{"path": "https://example.com/a.png", "alt": "ok"}])), "URI scheme"),
        ("data scheme", base_q(json!([{"path": "DATA:image/png;base64,AAAA", "alt": "ok"}])), "URI scheme"),
        ("javascript scheme", base_q(json!([{"path": "  javaScript:alert(1)", "alt": "ok"}])), "URI scheme"),
        ("file scheme", base_q(json!([{"path": "File:///etc/passwd", "alt": "ok"}])), "URI scheme"),
        ("custom scheme", base_q(json!([{"path": "ftp://example.com/a.png", "alt": "ok"}])), "URI scheme"),
        ("traversal", base_q(json!([{"path": "sub/../ok.png", "alt": "ok"}])), ".."),
        ("outside root", base_q(json!([{"path": outside.to_str().unwrap(), "alt": "ok"}])), "outside"),
        ("hidden relative component", base_q(json!([{"path": ".hidden/pic.png", "alt": "ok"}])), "hidden"),
        ("secret list", base_q(json!([{"path": "keys/server.key", "alt": "ok"}])), "secret"),
        ("extension mismatch", base_q(json!([{"path": "fake.jpg", "alt": "ok"}])), "extension expects"),
        ("unsupported extension", base_q(json!([{"path": "readme.txt", "alt": "ok"}])), "unsupported"),
        ("svg doctype", base_q(json!([{"path": "doctype.svg", "alt": "ok"}])), "DOCTYPE"),
        ("svg entity", base_q(json!([{"path": "entity.svg", "alt": "ok"}])), "ENTITY"),
        ("svg bad root", base_q(json!([{"path": "bad.svg", "alt": "ok"}])), "<svg>"),
    ];

    for (name, q, expects) in cases {
        w.put("ask.json", &json!([q]).to_string());
        w.refused_exit1(&["open", "add", "--ask", "ask.json"], expects);
        assert!(w.open().is_empty(), "case {name} wrote to open.md");
    }

    // `open` also refuses .svg targets (local and URL).
    let open_svg_local = json!({
        "title": "SVG open link", "question": "Which?", "why": "Test.",
        "answers": [{"say": "A", "means": "A"}, {"say": "B", "means": "B"}],
        "open": "doc.svg"
    });
    w.put("ask.json", &json!([open_svg_local]).to_string());
    w.refused_exit1(&["open", "add", "--ask", "ask.json"], "open");

    let open_svg_url = json!({
        "title": "SVG URL link", "question": "Which?", "why": "Test.",
        "answers": [{"say": "A", "means": "A"}, {"say": "B", "means": "B"}],
        "open": "https://example.com/diagram.SVG?v=1"
    });
    w.put("ask.json", &json!([open_svg_url]).to_string());
    w.refused_exit1(&["open", "add", "--ask", "ask.json"], "open");

    // >2 MiB per image refused.
    let mut big = PNG_BYTES.to_vec();
    big.resize(2 * 1024 * 1024 + 1, 0);
    w.write_proj("big.png", &big);
    w.put("ask.json", &json!([base_q(json!([{"path": "big.png", "alt": "too big"}]))]).to_string());
    w.refused_exit1(&["open", "add", "--ask", "ask.json"], "2 MiB");

    // >10 MiB total across all questions in a batch refused.
    let mut two_mb = PNG_BYTES.to_vec();
    two_mb.resize(2 * 1024 * 1024, 0);
    for i in 1..=6 {
        w.write_proj(&format!("m{i}.png"), &two_mb);
    }
    let batch: Vec<Value> = (1..=6)
        .map(|i| base_q(json!([{"path": format!("m{i}.png"), "alt": format!("m{i}")}])))
        .collect();
    w.put("ask.json", &json!(batch).to_string());
    w.refused_exit1(&["open", "add", "--ask", "ask.json"], "10 MiB");
}

#[test]
fn rev_7_check_15_render_safety_escaping_links_and_light_dark_grid() {
    let w = World::new_under_hidden_ancestor();
    // Spaces + script-like characters in filename/alt to verify percent-encoding and escaping.
    w.write_proj("light shot.png", PNG_BYTES);
    w.write_proj("dark.jpg", JPEG_BYTES);
    w.write_proj("extra.webp", WEBP_BYTES);
    w.write_reviews("diagram.svg", SVG_BYTES);

    let q = base_q(json!([
        {"path": "light shot.png", "alt": "Light <script>alert(1)</script> & \"quote\"", "variant": "light"},
        {"path": "dark.jpg", "alt": "Dark view", "variant": "dark"},
        {"path": "diagram.svg", "alt": "Inline SVG check"},
        {"path": "extra.webp", "alt": "WebP preview"}
    ]));
    w.put("ask.json", &json!([q]).to_string());
    w.ok(&["open", "add", "--ask", "ask.json"]);

    // open.md stores metadata + sha256, NEVER raw base64 data URIs.
    let open_md = w.open();
    assert!(open_md.contains("sha256:"), "{open_md}");
    assert!(!open_md.contains("data:image/"), "{open_md}");

    let html = w.dashboard();
    // Raw <script> from alt must be escaped in embedded JSON.
    assert!(!html.contains("<script>alert(1)</script>"), "unescaped script tag in dashboard");
    // No raw inline <svg> from the question's SVG file.
    assert!(!html.contains("<rect width=\"10\" height=\"10\""), "SVG rendered inline instead of data URI");
    // Light/Dark grid CSS exists in the dashboard template.
    assert!(html.contains("img-pair"), "missing side-by-side img-pair grid class");

    let asks = extract_asks(&html);
    assert_eq!(asks.len(), 1);
    let imgs = asks[0]["images"].as_array().expect("images array");
    assert_eq!(imgs.len(), 4);

    // Raster light PNG: valid, data URI, percent-encoded file:// link.
    assert_eq!(imgs[0]["valid"], true);
    assert!(imgs[0]["data_uri"].as_str().unwrap().starts_with("data:image/png;base64,"));
    assert!(imgs[0]["file_link"].as_str().unwrap().contains("light%20shot.png"));

    // Raster dark JPEG: valid, data URI, file:// link.
    assert_eq!(imgs[1]["valid"], true);
    assert!(imgs[1]["data_uri"].as_str().unwrap().starts_with("data:image/jpeg;base64,"));
    assert!(imgs[1]["file_link"].as_str().unwrap().starts_with("file://"));

    // SVG from reviews/: valid, data URI, NO clickable file:// link!
    assert_eq!(imgs[2]["valid"], true);
    assert!(imgs[2]["data_uri"].as_str().unwrap().starts_with("data:image/svg+xml;base64,"));
    assert!(imgs[2]["file_link"].is_null(), "SVG must never emit a clickable file:// link: {}", imgs[2]);

    // WebP: valid, data URI, file:// link.
    assert_eq!(imgs[3]["valid"], true);
    assert!(imgs[3]["data_uri"].as_str().unwrap().starts_with("data:image/webp;base64,"));
    assert!(imgs[3]["file_link"].as_str().unwrap().starts_with("file://"));
}

#[test]
fn rev_7_check_16_swapped_or_missing_image_lapses_answer_and_never_blocks_remake() {
    let w = World::new();
    w.write_proj("shot.png", PNG_BYTES);
    let q = base_q(json!([{"path": "shot.png", "alt": "Current screen", "variant": "light"}]));
    w.put("ask.json", &json!([q]).to_string());
    w.ok(&["open", "add", "--ask", "ask.json"]);

    let list1 = w.json(&["open", "list"]);
    let hash1 = list1["waiting"][0]["ask"]["hash"].as_str().unwrap().to_string();
    let sha1 = list1["waiting"][0]["ask"]["images"][0]["sha256"].as_str().unwrap().to_string();
    assert_ne!(sha1, "missing");

    // Answer the question with hash1.
    w.ok(&["open", "answer", "O-1", "--hash", &hash1, "--pick", "1"]);
    let list_owed = w.json(&["open", "list"]);
    assert_eq!(list_owed["owed"].as_array().unwrap().len(), 1);

    // Swap bytes on disk -> hash changes, answer lapses, open list moves it back to waiting!
    w.write_proj("shot.png", PNG_BYTES_2);
    let list_swapped = w.json(&["open", "list"]);
    assert_eq!(list_swapped["waiting"].as_array().unwrap().len(), 1);
    let hash2 = list_swapped["waiting"][0]["ask"]["hash"].as_str().unwrap().to_string();
    let sha2 = list_swapped["waiting"][0]["ask"]["images"][0]["sha256"].as_str().unwrap().to_string();
    assert_ne!(hash1, hash2);
    assert_ne!(sha1, sha2);
    assert_eq!(list_swapped["waiting"][0]["ask"]["lapsed"], true);

    // Answering with old hash1 is refused.
    let (out, code) = w.run(&["open", "answer", "O-1", "--hash", &hash1, "--pick", "2"]);
    assert!((code == 1 || code == 2) && out.contains("changed since"), "code={code} out={out}");

    // Delete image on disk -> dashboard remake MUST succeed and show missing placeholder with sha256: "missing".
    std::fs::remove_file(w.proj.join("shot.png")).unwrap();

    // Dashboard remake MUST succeed and show missing placeholder with sha256: "missing".
    w.ok(&["spec", "review", "--dashboard"]);
    let asks = extract_asks(&w.dashboard());
    assert_eq!(asks[0]["images"][0]["valid"], false);
    assert_eq!(asks[0]["images"][0]["sha256"], "missing");
    assert_eq!(asks[0]["lapsed"], true);

    let hash_missing = asks[0]["hash"].as_str().unwrap().to_string();
    assert_ne!(hash_missing, hash1);
    assert_ne!(hash_missing, hash2);

    // Answering against the missing-state hash STILL works (never blocks filing).
    w.ok(&["open", "answer", "O-1", "--hash", &hash_missing, "--pick", "2"]);
    let list_after = w.json(&["open", "list"]);
    assert_eq!(list_after["owed"].as_array().unwrap().len(), 1);
}

#[test]
fn rev_7_over_cap_image_answered_filed_and_closed_with_page_missing_hash() {
    let w = World::new();
    let mut two_mb = PNG_BYTES.to_vec();
    two_mb.resize(2 * 1024 * 1024, 0);
    for i in 1..=5 {
        w.write_proj(&format!("p{i}.png"), &two_mb);
    }
    // First 5 questions fill exactly 10 MiB.
    let batch: Vec<Value> = (1..=5)
        .map(|i| {
            let mut q = base_q(json!([{"path": format!("p{i}.png"), "alt": format!("p{i}")}]));
            q["title"] = json!(format!("Image {i}"));
            q
        })
        .collect();
    w.put("ask.json", &json!(batch).to_string());
    w.ok(&["open", "add", "--ask", "ask.json"]);

    // Add a 6th question with a small image (total is 10 MiB + small -> add with small bytes first,
    // then grow p6.png to 1 MiB so the page exceeds 10 MiB on disk).
    w.write_proj("p6.png", PNG_BYTES);
    let mut q6 = base_q(json!([{"path": "p6.png", "alt": "p6 over cap"}]));
    q6["title"] = json!("Image 6");
    w.put("ask6.json", &json!([q6]).to_string());
    // Replace p1.png temporarily with PNG_BYTES so adding q6 succeeds, then restore p1.png to 2 MiB.
    w.write_proj("p1.png", PNG_BYTES);
    w.ok(&["open", "add", "--ask", "ask6.json"]);
    w.write_proj("p1.png", &two_mb);

    // Dashboard and `open list` both mark O-6's image as `"missing"` due to the 10 MiB page-wide cap.
    w.ok(&["spec", "review", "--dashboard"]);
    let asks = extract_asks(&w.dashboard());
    let o6_page = asks.iter().find(|a| a["id"] == "O-6").expect("O-6 on dashboard");
    assert_eq!(o6_page["images"][0]["valid"], false);
    assert_eq!(o6_page["images"][0]["sha256"], "missing");
    let page_hash = o6_page["hash"].as_str().unwrap().to_string();

    let list = w.json(&["open", "list"]);
    let o6_list = list["waiting"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "O-6")
        .expect("O-6 in waiting");
    assert_eq!(o6_list["ask"]["hash"].as_str().unwrap(), page_hash);
    assert_eq!(o6_list["ask"]["images"][0]["sha256"], "missing");

    // Answering O-6 with the page's `"missing"` hash succeeds (no perpetual "changed since" loop!).
    w.ok(&["open", "answer", "O-6", "--hash", &page_hash, "--pick", "2", "Over-cap pick"]);
    let after = w.json(&["open", "list"]);
    assert!(after["owed"].as_array().unwrap().iter().any(|e| e["id"] == "O-6"));

    // Closing O-6 with `--given 1` also succeeds using the same page-wide 10 MiB resolver.
    w.ok(&["open", "close", "O-6", "--told", "Recorded", "--given", "1"]);
    let closed_list = w.json(&["open", "list", "--closed"]);
    assert!(closed_list["closed"].as_array().unwrap().iter().any(|e| e["id"] == "O-6"));
}

#[test]
fn rev_7_closed_question_retains_recorded_answer_after_image_deleted_or_swapped() {
    let w = World::new();
    w.write_proj("shot.png", PNG_BYTES);
    let q = base_q(json!([{"path": "shot.png", "alt": "Final screen"}]));
    w.put("ask.json", &json!([q]).to_string());
    w.ok(&["open", "add", "--ask", "ask.json"]);

    let list = w.json(&["open", "list"]);
    let hash = list["waiting"][0]["ask"]["hash"].as_str().unwrap().to_string();
    w.ok(&["open", "answer", "O-1", "--hash", &hash, "--pick", "2", "Ship solid fill"]);
    w.ok(&["open", "close", "O-1", "--told", "Shipped solid fill", "--given", "1"]);

    // Swap image on disk after close -> recorded answer MUST remain intact on the dashboard.
    w.write_proj("shot.png", PNG_BYTES_2);
    w.ok(&["spec", "review", "--dashboard"]);
    let asks = extract_asks(&w.dashboard());
    assert_eq!(asks[0]["closed"], true);
    assert_eq!(asks[0]["lapsed"], false);
    assert_eq!(asks[0]["given"]["n"], 1);
    assert_eq!(asks[0]["given"]["pick"], 2);
    assert_eq!(asks[0]["given"]["words"], "Ship solid fill");

    // Delete image on disk after close -> recorded answer MUST still remain intact on the dashboard.
    std::fs::remove_file(w.proj.join("shot.png")).unwrap();
    w.ok(&["spec", "review", "--dashboard"]);
    let asks = extract_asks(&w.dashboard());
    assert_eq!(asks[0]["closed"], true);
    assert_eq!(asks[0]["lapsed"], false);
    assert_eq!(asks[0]["given"]["n"], 1);
    assert_eq!(asks[0]["given"]["pick"], 2);
    assert_eq!(asks[0]["given"]["words"], "Ship solid fill");
    assert_eq!(asks[0]["images"][0]["sha256"], "missing");

    // `open list --closed --json` also retains the recorded answer.
    let closed = w.json(&["open", "list", "--closed"]);
    assert_eq!(closed["closed"][0]["ask"]["given"]["n"], 1);
    assert_eq!(closed["closed"][0]["ask"]["given"]["pick"], 2);
    assert_eq!(closed["closed"][0]["ask"]["lapsed"], false);
}

#[test]
fn rev_7_status_matches_open_list_after_image_swap_and_deletion() {
    let w = World::new();
    w.write_proj("shot.png", PNG_BYTES);
    let q = base_q(json!([{"path": "shot.png", "alt": "Status check"}]));
    w.put("ask.json", &json!([q]).to_string());
    w.ok(&["open", "add", "--ask", "ask.json"]);

    let list1 = w.json(&["open", "list"]);
    let hash1 = list1["waiting"][0]["ask"]["hash"].as_str().unwrap().to_string();
    w.ok(&["open", "answer", "O-1", "--hash", &hash1, "--pick", "1"]);

    // While image is unchanged, both `open list` and `status` show 1 owed, 0 waiting.
    let s1 = w.json(&["status"]);
    assert_eq!(s1["open"]["owed"]["count"], 1);
    assert_eq!(s1["open"]["waiting"]["count"], 0);

    // Swap image on disk -> answer lapses; `status` MUST agree with `open list` (0 owed, 1 waiting).
    w.write_proj("shot.png", PNG_BYTES_2);
    let list_swap = w.json(&["open", "list"]);
    let s_swap = w.json(&["status"]);
    assert_eq!(list_swap["owed"].as_array().unwrap().len(), 0);
    assert_eq!(list_swap["waiting"].as_array().unwrap().len(), 1);
    assert_eq!(s_swap["open"]["owed"]["count"], 0);
    assert_eq!(s_swap["open"]["waiting"]["count"], 1);
    assert_eq!(
        s_swap["open"]["waiting"]["entries"][0]["ask"]["hash"],
        list_swap["waiting"][0]["ask"]["hash"]
    );
    assert_eq!(s_swap["open"]["waiting"]["entries"][0]["ask"]["lapsed"], true);

    // Delete image on disk -> `status` STILL agrees with `open list` (0 owed, 1 waiting, sha256: "missing").
    std::fs::remove_file(w.proj.join("shot.png")).unwrap();
    let list_del = w.json(&["open", "list"]);
    let s_del = w.json(&["status"]);
    assert_eq!(list_del["owed"].as_array().unwrap().len(), 0);
    assert_eq!(list_del["waiting"].as_array().unwrap().len(), 1);
    assert_eq!(s_del["open"]["owed"]["count"], 0);
    assert_eq!(s_del["open"]["waiting"]["count"], 1);
    assert_eq!(
        s_del["open"]["waiting"]["entries"][0]["ask"]["images"][0]["sha256"],
        "missing"
    );
}

#[test]
fn rev_7_ordinary_owed_entries_never_appear_on_decisions_page() {
    let w = World::new();
    // An ordinary `open add '<request>'` creates an Owed row with no `ask`.
    w.ok(&["open", "add", "Write the release notes"]);
    let list = w.json(&["open", "list"]);
    assert_eq!(list["owed"].as_array().unwrap().len(), 1);

    // An `ask` question that has been answered moves to Owed with an `ask`.
    w.write_proj("shot.png", PNG_BYTES);
    let q = base_q(json!([{"path": "shot.png", "alt": "Owed ask"}]));
    w.put("ask.json", &json!([q]).to_string());
    w.ok(&["open", "add", "--ask", "ask.json"]);
    let list2 = w.json(&["open", "list"]);
    let hash = list2["waiting"][0]["ask"]["hash"].as_str().unwrap().to_string();
    w.ok(&["open", "answer", "O-2", "--hash", &hash, "--pick", "1"]);

    // Regenerate dashboard: only O-2 (Owed with ask) appears; O-1 (ordinary Owed) does not.
    w.ok(&["spec", "review", "--dashboard"]);
    let asks = extract_asks(&w.dashboard());
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0]["id"], "O-2");
    assert!(!w.dashboard().contains("Write the release notes"));
}
