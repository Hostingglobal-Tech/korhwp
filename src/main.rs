//! korhwp — HWPX → Markdown CLI (Rust, 순수 zip + quick-xml).
use anyhow::{Context, Result, bail};
use clap::Parser;
use std::io::Read;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(version, about = "korhwp — HWPX (OWPML KS X 6101) → Markdown CLI")]
struct Args {
    /// HWPX 파일 경로
    input: PathBuf,
    /// 출력 파일 (기본 stdout)
    #[arg(long, short = 'o')]
    out: Option<PathBuf>,
    /// XML dump 모드 (section0.xml 원본 출력)
    #[arg(long)]
    dump_xml: bool,
    /// 표 유지 (markdown table). false 면 텍스트만
    #[arg(long, default_value_t = true)]
    keep_tables: bool,
    /// JSON 구조 출력 (섹션 단위)
    #[arg(long)]
    json: bool,
}

struct Section {
    number: usize,
    text: String,
    tables: Vec<Vec<Vec<String>>>,
}

fn read_hwpx(path: &std::path::Path) -> Result<Vec<(String, Vec<u8>)>> {
    let file = std::fs::File::open(path).with_context(|| format!("open {:?}", path))?;
    let mut zip = zip::ZipArchive::new(file).context("HWPX is not a valid zip")?;
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        let name = f.name().to_string();
        let mut buf = Vec::new();
        f.read_to_end(&mut buf)?;
        out.push((name, buf));
    }
    Ok(out)
}

fn extract_text_runs(xml: &str) -> Section {
    use quick_xml::events::Event;
    use quick_xml::Reader;
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut text_parts: Vec<String> = Vec::new();
    let mut tables: Vec<Vec<Vec<String>>> = Vec::new();
    let mut in_t = false;
    let mut in_tbl = false;
    let mut cur_table: Vec<Vec<String>> = Vec::new();
    let mut cur_row: Vec<String> = Vec::new();
    let mut cell_buf = String::new();
    let mut in_cell = false;
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let local = name.rsplit(':').next().unwrap_or(&name).to_string();
                match local.as_str() {
                    "t" => in_t = true,
                    "tbl" => { in_tbl = true; cur_table.clear(); }
                    "tr" => cur_row.clear(),
                    "tc" | "cellspan" => { in_cell = true; cell_buf.clear(); }
                    "p" => {
                        if !in_tbl { text_parts.push("\n".into()); }
                    }
                    "lineBreak" | "linesegarray" => {
                        if in_cell { cell_buf.push(' '); } else { text_parts.push(" ".into()); }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                let local = name.rsplit(':').next().unwrap_or(&name).to_string();
                match local.as_str() {
                    "t" => in_t = false,
                    "tbl" => { in_tbl = false; tables.push(cur_table.clone()); }
                    "tr" => cur_table.push(cur_row.clone()),
                    "tc" | "cellspan" => { in_cell = false; cur_row.push(cell_buf.trim().to_string()); }
                    _ => {}
                }
            }
            Ok(Event::Text(t)) => {
                let s = t.unescape().unwrap_or_default().into_owned();
                if in_t {
                    if in_cell { cell_buf.push_str(&s); }
                    else if !in_tbl { text_parts.push(s); }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    Section {
        number: 0,
        text: text_parts.join(""),
        tables,
    }
}

fn markdown_table(tbl: &[Vec<String>]) -> String {
    if tbl.is_empty() { return String::new(); }
    let cols = tbl.iter().map(|r| r.len()).max().unwrap_or(0);
    if cols == 0 { return String::new(); }
    let mut s = String::new();
    // header = first row
    let first = &tbl[0];
    s.push_str("| ");
    for i in 0..cols { s.push_str(&first.get(i).cloned().unwrap_or_default()); s.push_str(" | "); }
    s.push('\n');
    s.push_str("| ");
    for _ in 0..cols { s.push_str("--- | "); }
    s.push('\n');
    for row in &tbl[1..] {
        s.push_str("| ");
        for i in 0..cols { s.push_str(&row.get(i).cloned().unwrap_or_default()); s.push_str(" | "); }
        s.push('\n');
    }
    s
}

fn main() -> Result<()> {
    let args = Args::parse();
    if !args.input.exists() { bail!("file not found: {:?}", args.input); }

    let entries = read_hwpx(&args.input)?;
    let section_xmls: Vec<(String, String)> = entries.iter()
        .filter(|(n, _)| (n.ends_with(".xml") && (n.contains("section") || n == "Contents/section0.xml")) )
        .map(|(n, b)| (n.clone(), String::from_utf8_lossy(b).into_owned()))
        .collect();

    if args.dump_xml {
        for (n, x) in &section_xmls {
            println!("=== {} ===", n);
            println!("{}", x);
        }
        return Ok(());
    }

    if section_xmls.is_empty() {
        // try any xml with text content
        let fallback: Vec<(String, String)> = entries.iter()
            .filter(|(n, _)| n.ends_with(".xml"))
            .map(|(n, b)| (n.clone(), String::from_utf8_lossy(b).into_owned()))
            .collect();
        if fallback.is_empty() { bail!("no xml found in HWPX"); }
        eprintln!("[warn] no section*.xml, using fallback: {} files", fallback.len());
    }

    let mut output = String::new();
    for (i, (name, xml)) in section_xmls.iter().enumerate() {
        let sec = extract_text_runs(xml);
        if args.json {
            let row = serde_json::json!({
                "section": i,
                "file": name,
                "text": sec.text,
                "tables": sec.tables,
            });
            output.push_str(&serde_json::to_string(&row).unwrap());
            output.push('\n');
        } else {
            output.push_str(&format!("<!-- section {} ({}) -->\n\n", i, name));
            let text = sec.text.trim();
            if !text.is_empty() { output.push_str(text); output.push_str("\n\n"); }
            if args.keep_tables {
                for (ti, tbl) in sec.tables.iter().enumerate() {
                    output.push_str(&format!("\n### Table {}.{}\n\n", i, ti));
                    output.push_str(&markdown_table(tbl));
                    output.push('\n');
                }
            }
        }
    }

    match args.out {
        Some(p) => std::fs::write(&p, &output).with_context(|| format!("write {:?}", p))?,
        None => print!("{}", output),
    }
    Ok(())
}
