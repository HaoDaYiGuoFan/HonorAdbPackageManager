//! Minimal dependency-free `.xlsx` writer (OpenXML SpreadsheetML).
//! Supports multiple sheets, bold header row, inline strings and numbers.
//! Excel and WPS can open the output directly.

use anyhow::Context;
use std::io::Write;
use std::path::Path;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

#[derive(Clone, Debug)]
pub enum XCell {
    Text(String),
    Num(f64),
    Int(i64),
}

impl From<&str> for XCell {
    fn from(v: &str) -> Self {
        XCell::Text(v.to_string())
    }
}

impl From<String> for XCell {
    fn from(v: String) -> Self {
        XCell::Text(v)
    }
}

impl From<i64> for XCell {
    fn from(v: i64) -> Self {
        XCell::Int(v)
    }
}

impl From<i32> for XCell {
    fn from(v: i32) -> Self {
        XCell::Int(v as i64)
    }
}

impl From<usize> for XCell {
    fn from(v: usize) -> Self {
        XCell::Int(v as i64)
    }
}

impl From<f64> for XCell {
    fn from(v: f64) -> Self {
        XCell::Num(v)
    }
}

pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<XCell>>,
}

impl Sheet {
    pub fn new(name: impl Into<String>, rows: Vec<Vec<XCell>>) -> Self {
        Self {
            name: name.into(),
            rows,
        }
    }
}

pub fn write_xlsx(path: &Path, sheets: &[Sheet]) -> anyhow::Result<()> {
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(dir);
        }
    }
    let file = std::fs::File::create(path).with_context(|| format!("无法创建 {}", path.display()))?;
    let mut zip = ZipWriter::new(file);
    let opt = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    add(&mut zip, opt, "[Content_Types].xml", &content_types(sheets.len()))?;
    add(
        &mut zip,
        opt,
        "_rels/.rels",
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#,
    )?;
    add(&mut zip, opt, "xl/workbook.xml", &workbook(sheets))?;
    add(&mut zip, opt, "xl/_rels/workbook.xml.rels", &workbook_rels(sheets.len()))?;
    add(
        &mut zip,
        opt,
        "xl/styles.xml",
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <fonts count="2">
    <font><sz val="11"/><name val="Calibri"/></font>
    <font><b/><sz val="11"/><name val="Calibri"/></font>
  </fonts>
  <fills count="2">
    <fill><patternFill patternType="none"/></fill>
    <fill><patternFill patternType="gray125"/></fill>
  </fills>
  <borders count="1"><border/></borders>
  <cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
  <cellXfs count="2">
    <xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>
    <xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/>
  </cellXfs>
</styleSheet>"#,
    )?;
    for (i, sheet) in sheets.iter().enumerate() {
        add(&mut zip, opt, &format!("xl/worksheets/sheet{}.xml", i + 1), &sheet_xml(&sheet.rows))?;
    }
    zip.finish().context("写入 xlsx 压缩包失败")?;
    Ok(())
}

fn add<W: Write + std::io::Seek>(
    zip: &mut ZipWriter<W>,
    opt: SimpleFileOptions,
    name: &str,
    content: &str,
) -> anyhow::Result<()> {
    zip.start_file(name, opt)?;
    zip.write_all(content.as_bytes())?;
    Ok(())
}

fn content_types(sheet_count: usize) -> String {
    let mut s = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
"#,
    );
    for i in 1..=sheet_count {
        s.push_str(&format!(
            "  <Override PartName=\"/xl/worksheets/sheet{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>\n"
        ));
    }
    s.push_str("</Types>");
    s
}

fn workbook(sheets: &[Sheet]) -> String {
    let mut s = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets>
"#,
    );
    for (i, sheet) in sheets.iter().enumerate() {
        s.push_str(&format!(
            "    <sheet name=\"{}\" sheetId=\"{}\" r:id=\"rId{}\"/>\n",
            esc(&sheet.name),
            i + 1,
            i + 1
        ));
    }
    s.push_str("  </sheets>\n</workbook>");
    s
}

fn workbook_rels(sheet_count: usize) -> String {
    let mut s = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
"#,
    );
    for i in 1..=sheet_count {
        s.push_str(&format!(
            "  <Relationship Id=\"rId{i}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>\n"
        ));
    }
    s.push_str(&format!(
        "  <Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\n</Relationships>",
        sheet_count + 1
    ));
    s
}

fn sheet_xml(rows: &[Vec<XCell>]) -> String {
    let mut s = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>
"#,
    );
    for (r, row) in rows.iter().enumerate() {
        s.push_str(&format!("    <row r=\"{}\">", r + 1));
        for (c, cell) in row.iter().enumerate() {
            let cell_ref = format!("{}{}", column_name(c + 1), r + 1);
            let style = if r == 0 { " s=\"1\"" } else { "" };
            match cell {
                XCell::Num(d) => {
                    s.push_str(&format!(
                        "<c r=\"{cell_ref}\"{style}><v>{}</v></c>",
                        num_text(*d)
                    ));
                }
                XCell::Int(i) => {
                    s.push_str(&format!("<c r=\"{cell_ref}\"{style}><v>{i}</v></c>"));
                }
                XCell::Text(t) => {
                    s.push_str(&format!(
                        "<c r=\"{cell_ref}\" t=\"inlineStr\"{style}><is><t xml:space=\"preserve\">{}</t></is></c>",
                        esc(t)
                    ));
                }
            }
        }
        s.push_str("</row>\n");
    }
    s.push_str("  </sheetData></worksheet>");
    s
}

fn num_text(d: f64) -> String {
    if !d.is_finite() {
        return "0".to_string();
    }
    let s = format!("{d:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

/// 1 -> A, 27 -> AA
fn column_name(mut index: usize) -> String {
    let mut chars: Vec<char> = Vec::new();
    while index > 0 {
        let rem = (index - 1) % 26;
        chars.push((b'A' + rem as u8) as char);
        index = (index - 1) / 26;
    }
    chars.iter().rev().collect()
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_names() {
        assert_eq!(column_name(1), "A");
        assert_eq!(column_name(26), "Z");
        assert_eq!(column_name(27), "AA");
        assert_eq!(column_name(28), "AB");
    }

    #[test]
    fn writes_readable_xlsx() {
        let dir = std::env::temp_dir().join("honor_xlsx_test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("test.xlsx");
        let sheets = vec![
            Sheet::new(
                "明细",
                vec![
                    vec![XCell::from("时间"), XCell::from("FPS")],
                    vec![XCell::from("12:00:01"), XCell::from(60)],
                ],
            ),
            Sheet::new("摘要", vec![vec![XCell::from("指标"), XCell::from("数值")], vec![XCell::from("平均"), XCell::from(59.5f64)]]),
        ];
        write_xlsx(&path, &sheets).unwrap();
        let f = std::fs::File::open(&path).unwrap();
        let mut archive = zip::ZipArchive::new(f).unwrap();
        let names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().to_string())
            .collect();
        assert!(names.contains(&"xl/workbook.xml".to_string()));
        assert!(names.contains(&"xl/worksheets/sheet2.xml".to_string()));
        let mut content = String::new();
        std::io::Read::read_to_string(
            &mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(),
            &mut content,
        )
        .unwrap();
        assert!(content.contains("明细时间") || content.contains(">时间<"));
        assert!(content.contains("<v>60</v>"));
    }
}
