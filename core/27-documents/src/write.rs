//! The write path: oxidize-pdf generation only. Its
//! parser and its OCR trait are not used here; the
//! read path belongs to unpdf and pdf-inspector.

use crate::error::DocumentError;
use crate::spec::PdfSpec;
use crate::types::WriteDefaults;

/// Write one PDF from a structured spec, with a
/// diagnostics sink. Standard fonts only in this
/// release; no font embedding.
#[cfg(feature = "write")]
pub fn write_pdf_with_log(
    spec: &PdfSpec,
    defaults: &WriteDefaults,
    log: &dyn Fn(&str),
) -> Result<Vec<u8>, DocumentError> {
    use oxidize_pdf::text::Table;
    use oxidize_pdf::{Document, Font, Page};

    let (page_width, page_height) = match defaults.page_size.as_str() {
        "A4" => (595.0, 842.0),
        "Letter" => (612.0, 792.0),
        other => {
            let e = DocumentError::failed(format!(
                "The page size word \"{other}\" is not one this app knows. Use A4 or Letter in the documents_write_page_size setting."
            ));
            log(&format!("documents: write refused: {e}"));
            return Err(e);
        }
    };
    if defaults.margin_points <= 0.0 || defaults.base_font_points <= 0.0 {
        let e = DocumentError::failed(
            "The write defaults are not usable: margins and the base font size must both be above zero.",
        );
        log(&format!("documents: write refused: {e}"));
        return Err(e);
    }
    let margin = defaults.margin_points;
    let base = defaults.base_font_points;
    let top_y = page_height - margin;

    let mut doc = Document::new();
    if !spec.title.is_empty() {
        doc.set_title(&spec.title);
    }
    if !spec.author.is_empty() {
        doc.set_author(&spec.author);
    }
    doc.set_creator("Alpha83");

    let new_page = |doc: &Document| -> Page {
        let mut page = if defaults.page_size == "Letter" {
            doc.new_page_letter()
        } else {
            doc.new_page_a4()
        };
        page.set_margins(margin, margin, margin, margin);
        page
    };

    let mut page = new_page(&doc);
    let mut y = top_y;

    if !spec.title.is_empty() {
        let size = base * 2.0;
        page.text()
            .set_font(Font::HelveticaBold, size)
            .at(margin, y - size)
            .write(&spec.title)
            .map_err(DocumentError::failed)?;
        y -= size * 1.8;
    }

    for (section_idx, section) in spec.sections.iter().enumerate() {
        if section.page_break_before && (section_idx > 0 || y < top_y) {
            doc.add_page(page);
            page = new_page(&doc);
            y = top_y;
        }
        if !section.heading.is_empty() {
            if y < margin + base * 4.0 {
                doc.add_page(page);
                page = new_page(&doc);
                y = top_y;
            }
            let size = base * 1.4;
            page.text()
                .set_font(Font::HelveticaBold, size)
                .at(margin, y - size)
                .write(&section.heading)
                .map_err(DocumentError::failed)?;
            y -= size * 1.7;
        }
        for paragraph in &section.paragraphs {
            if y < margin + base * 3.0 {
                doc.add_page(page);
                page = new_page(&doc);
                y = top_y;
            }
            let mut flow = page.text_flow();
            flow.set_font(Font::Helvetica, base);
            flow.set_line_height(1.4);
            flow.at(margin, y);
            flow.write_paragraph(paragraph)
                .map_err(DocumentError::failed)?;
            let (_, end_y) = flow.cursor_position();
            page.add_text_flow(&flow);
            y = end_y - base * 0.6;
        }
        for item in &section.bullets {
            if y < margin + base * 3.0 {
                doc.add_page(page);
                page = new_page(&doc);
                y = top_y;
            }
            let mut flow = page.text_flow();
            flow.set_font(Font::Helvetica, base);
            flow.set_line_height(1.4);
            flow.at(margin, y);
            flow.write_paragraph(&format!("\u{2022} {item}"))
                .map_err(DocumentError::failed)?;
            let (_, end_y) = flow.cursor_position();
            page.add_text_flow(&flow);
            y = end_y - base * 0.3;
        }
        for table_spec in &section.tables {
            let columns = table_spec
                .header
                .len()
                .max(table_spec.rows.iter().map(|r| r.len()).max().unwrap_or(0));
            if columns == 0 {
                continue;
            }
            let row_height = base * 2.0;
            let needed = row_height * (table_spec.rows.len() as f64 + 1.0) + base;
            if y - needed < margin {
                doc.add_page(page);
                page = new_page(&doc);
                y = top_y;
            }
            let width_each = (page_width - margin * 2.0) / columns as f64;
            let mut table = Table::new(vec![width_each; columns]);
            table.set_position(margin, y);
            if !table_spec.header.is_empty() {
                let mut header = table_spec.header.clone();
                header.resize(columns, String::new());
                table
                    .add_header_row(header)
                    .map_err(DocumentError::failed)?;
            }
            for row in &table_spec.rows {
                let mut cells = row.clone();
                cells.resize(columns, String::new());
                table.add_row(cells).map_err(DocumentError::failed)?;
            }
            page.add_table(&table).map_err(DocumentError::failed)?;
            y -= needed;
        }
        y -= base * 0.8;
    }

    doc.add_page(page);
    doc.to_bytes().map_err(|e| {
        let err = DocumentError::failed(format!("The PDF could not be written: {e}"));
        log(&format!("documents: write failed: {err}"));
        err
    })
}

/// Write one PDF from a structured spec. See
/// [`write_pdf_with_log`].
#[cfg(feature = "write")]
pub fn write_pdf(spec: &PdfSpec, defaults: &WriteDefaults) -> Result<Vec<u8>, DocumentError> {
    write_pdf_with_log(spec, defaults, &|_| {})
}

/// Stub for builds without the write feature.
#[cfg(not(feature = "write"))]
pub fn write_pdf_with_log(
    _spec: &PdfSpec,
    _defaults: &WriteDefaults,
    log: &dyn Fn(&str),
) -> Result<Vec<u8>, DocumentError> {
    let e = DocumentError::NotBuilt("write");
    log(&format!("documents: write refused: {e}"));
    Err(e)
}

/// Stub for builds without the write feature.
#[cfg(not(feature = "write"))]
pub fn write_pdf(spec: &PdfSpec, defaults: &WriteDefaults) -> Result<Vec<u8>, DocumentError> {
    write_pdf_with_log(spec, defaults, &|_| {})
}
