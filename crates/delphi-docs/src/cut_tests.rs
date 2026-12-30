//! `truncated` says that part of the file is not in the text, whatever the reason (LIB-25: such a text is never read in full).

use crate::zipfile::testutil::make_zip;
use crate::*;

fn read(bytes: &[u8], name: &str) -> Extract {
    extract(bytes, name, &Request::default(), &Limits::default()).unwrap()
}

/// `rows` rows of `cols` cells that hold `cell`.
fn sheet(rows: usize, cols: usize, cell: &str) -> String {
    let row = |r: usize| format!("<row r=\"{r}\">{}</row>", (1..=cols).map(|c| format!("<c r=\"{}{r}\" t=\"str\"><v>{cell}</v></c>", table::col_letters(c as u32))).collect::<String>());
    format!("<worksheet><sheetData>{}</sheetData></worksheet>", (1..=rows).map(row).collect::<String>())
}

fn xlsx(sheets: &[String]) -> Vec<u8> {
    let list: String = (1..=sheets.len()).map(|i| format!("<sheet name=\"S{i}\" r:id=\"rId{i}\"/>")).collect();
    let rels: String = (1..=sheets.len()).map(|i| format!("<Relationship Id=\"rId{i}\" Target=\"worksheets/s{i}.xml\"/>")).collect();
    let mut parts = vec![("xl/workbook.xml".to_string(), format!("<workbook><sheets>{list}</sheets></workbook>")), ("xl/_rels/workbook.xml.rels".into(), format!("<Relationships>{rels}</Relationships>"))];
    parts.extend(sheets.iter().enumerate().map(|(i, s)| (format!("xl/worksheets/s{}.xml", i + 1), s.clone())));
    make_zip(&parts.iter().map(|(n, b)| (n.as_str(), b.as_bytes(), 8)).collect::<Vec<_>>())
}

#[test]
fn a_workbook_says_when_rows_columns_cells_or_sheets_are_left_out() {
    let cut = |sheets: &[String]| read(&xlsx(sheets), "b.xlsx").truncated;
    assert!(!cut(&[sheet(50, 40, "x")]) && !cut(&[sheet(1, 1, &"x".repeat(200))]));
    assert!(cut(&[sheet(51, 2, "x")]), "the 51st row");
    assert!(cut(&[sheet(2, 41, "x")]), "the 41st column");
    assert!(cut(&[sheet(1, 1, &"x".repeat(201))]), "the end of a cell");
    assert!(read(&xlsx(&[sheet(1, 1, &"x".repeat(201))]), "b.xlsx").loss.iter().any(|l| l.contains("1 cell") && l.contains("200")));
    let small = || sheet(6, 2, "x");
    assert!(!cut(&[small(), small()]));
    assert!(cut(&[small(), sheet(7, 2, "x")]), "the seventh row of one of several sheets");
    assert!(!cut(&vec![small(); 10]) && cut(&vec![small(); 11]), "the eleventh sheet");
    assert!(cut(&["<worksheet><sheetData><row r=\"1\"><c r=\"A1\" t=\"str\"><v>x</v></c></row><row".into()]), "a sheet that stops early");
}

#[test]
fn an_opendocument_file_says_when_part_of_it_is_left_out() {
    let odf = |mime: &str, body: String| make_zip(&[("mimetype", mime.as_bytes(), 0), ("content.xml", format!("<office:document-content><office:body>{body}").as_bytes(), 8)]);
    let ods = |tables: &[String]| read(&odf("application/vnd.oasis.opendocument.spreadsheet", format!("<office:spreadsheet>{}</office:spreadsheet></office:body></office:document-content>", tables.concat())), "b.ods").truncated;
    let table = |rows: usize, more: &str| format!("<table:table table:name=\"T\">{}{more}</table:table>", "<table:table-row><table:table-cell><text:p>x</text:p></table:table-cell></table:table-row>".repeat(rows));
    assert!(!ods(&[table(50, "")]) && ods(&[table(51, "")]));
    assert!(!ods(&[table(6, ""), table(6, "")]) && ods(&[table(6, ""), table(7, "")]));
    assert!(!ods(&vec![table(1, ""); 10]) && ods(&vec![table(1, ""); 11]));
    assert!(ods(&[table(1, "<table:table-row><table:table-cell table:number-columns-repeated=\"21\"><text:p>x</text:p></table:table-cell></table:table-row>")]), "a cell that stands 21 times");
    assert!(!ods(&[table(1, "<table:table-row table:number-rows-repeated=\"1000\"><table:table-cell table:number-columns-repeated=\"900\"/></table:table-row>")]), "empty cells are nothing");
    let whole = "<office:text><text:p>kept</text:p></office:text></office:body></office:document-content>";
    let odt = |body: &str| read(&odf("application/vnd.oasis.opendocument.text", body.into()), "b.odt").truncated;
    assert!(!odt(whole) && odt("<office:text><text:p>kept</text:p><text:p"));
    let odp = |body: &str| read(&odf("application/vnd.oasis.opendocument.presentation", body.into()), "b.odp").truncated;
    let page = "<office:presentation><draw:page draw:name=\"P\"><text:p>kept</text:p></draw:page>";
    assert!(!odp(&format!("{page}</office:presentation></office:body></office:document-content>")) && odp(&format!("{page}<draw:page")));
}

#[test]
fn a_word_or_slide_file_that_stops_early_is_truncated() {
    let kept = "<w:p><w:r><w:t>kept</w:t></w:r></w:p>";
    let docx = |body: &str, notes: &str| read(&make_zip(&[("word/document.xml", format!("<w:document><w:body>{body}").as_bytes(), 0), ("word/footnotes.xml", notes.as_bytes(), 0)]), "a.docx");
    let (end, notes) = (format!("{kept}</w:body></w:document>"), "<w:footnotes><w:footnote w:id=\"2\"><w:p><w:r><w:t>kept</w:t></w:r></w:p></w:footnote>");
    assert!(!docx(&end, &format!("{notes}</w:footnotes>")).truncated);
    assert!(docx(&format!("{kept}<w:p"), &format!("{notes}</w:footnotes>")).truncated);
    let e = docx(&end, &format!("{notes}<w:footnote"));
    assert!(e.truncated && e.loss.iter().any(|l| l.contains("footnotes stop early")), "{:?}", e.loss);
    let pres = br#"<p:presentation><p:sldIdLst><p:sldId id="256" r:id="rId1"/></p:sldIdLst></p:presentation>"#;
    let rels = br#"<Relationships><Relationship Id="rId1" Type="x/slide" Target="slides/slide1.xml"/></Relationships>"#;
    let slide = "<p:sld><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>kept</a:t></a:r></a:p></p:txBody></p:sp>";
    let pptx = |name: &str, end: &str| read(&make_zip(&[("ppt/presentation.xml", pres, 0), ("ppt/_rels/presentation.xml.rels", rels, 0), (name, format!("{slide}{end}").as_bytes(), 0)]), "a.pptx").truncated;
    let end = "</p:spTree></p:cSld></p:sld>";
    assert!(!pptx("ppt/slides/slide1.xml", end));
    assert!(pptx("ppt/slides/slide1.xml", "<p:sp"), "a slide that stops early");
    assert!(pptx("ppt/slides/other.xml", end), "a slide that is missing");
    let notes = br#"<Relationships><Relationship Id="rId1" Type="x/notesSlide" Target="../notesSlides/notesSlide1.xml"/></Relationships>"#;
    let e = read(&make_zip(&[("ppt/presentation.xml", pres, 0), ("ppt/_rels/presentation.xml.rels", rels, 0), ("ppt/slides/slide1.xml", format!("{slide}{end}").as_bytes(), 0), ("ppt/slides/_rels/slide1.xml.rels", notes, 0)]), "a.pptx");
    assert!(e.truncated && e.loss.iter().any(|l| l.contains("the notes of slide 1 could not be read")), "{:?}", e.loss);
}

#[test]
fn a_table_a_notebook_and_a_large_data_file_say_when_they_are_shortened() {
    let row = |n: usize| vec!["x"; n].join(",") + "\n";
    assert!(!read(row(40).repeat(3).as_bytes(), "a.csv").truncated && read(row(41).repeat(3).as_bytes(), "a.csv").truncated);
    let notebook = |lines: usize| format!(r#"{{"nbformat":4,"cells":[{{"cell_type":"code","source":"x","outputs":[{{"output_type":"stream","text":"{}"}}]}}]}}"#, "y\\n".repeat(lines));
    assert!(!read(notebook(39).as_bytes(), "a.ipynb").truncated && read(notebook(60).as_bytes(), "a.ipynb").truncated);
    let list = |n: usize| format!("[{}1]", "\"some words\",".repeat(n));
    assert!(!read(list(20).as_bytes(), "a.json").truncated && read(list(9_000).as_bytes(), "a.json").truncated);
}
