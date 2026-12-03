#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

//! Styled two-sheet Excel report: a ranked summary and one row per feature group.

use std::fs;
use std::path::Path;

use inspector_features::{Analysis, FeatureDetail, FileSummary};
use rust_xlsxwriter::{Format, FormatAlign, FormatBorder, Workbook, Worksheet, XlsxError};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("spreadsheet error: {0}")]
    Spreadsheet(String),
}

pub type Result<T> = std::result::Result<T, Error>;

fn map_xlsx(e: XlsxError) -> Error {
    Error::Spreadsheet(e.to_string())
}

fn header_format() -> Format {
    Format::new().set_bold().set_background_color("#1F4E79").set_font_color("#FFFFFF").set_align(FormatAlign::Center).set_border(FormatBorder::Thin)
}

fn cell_format() -> Format {
    Format::new().set_border(FormatBorder::Thin)
}

fn write_summary(sheet: &mut Worksheet, rows: &[FileSummary]) -> Result<()> {
    let headers = ["排名", "文件", "状态", "孔", "凸台", "圆角", "倒角", "球面", "自由曲面", "特征总数", "警告数", "错误"];
    let hf = header_format();
    let cf = cell_format();
    let total_fmt = Format::new().set_bold().set_border(FormatBorder::Thin);
    for (col, name) in headers.iter().enumerate() {
        sheet.write_string_with_format(0, col as u16, *name, &hf).map_err(map_xlsx)?;
    }
    let mut sorted: Vec<&FileSummary> = rows.iter().collect();
    sorted.sort_by(|a, b| b.feature_total.cmp(&a.feature_total).then(a.path.cmp(&b.path)));
    for (i, row) in sorted.iter().enumerate() {
        let r = (i + 1) as u32;
        sheet.write_number_with_format(r, 0, (i + 1) as f64, &cf).map_err(map_xlsx)?;
        sheet.write_string_with_format(r, 1, row.path.to_string_lossy(), &cf).map_err(map_xlsx)?;
        sheet.write_string_with_format(r, 2, row.status.as_str(), &cf).map_err(map_xlsx)?;
        sheet.write_number_with_format(r, 3, row.hole_count as f64, &cf).map_err(map_xlsx)?;
        sheet.write_number_with_format(r, 4, row.boss_count as f64, &cf).map_err(map_xlsx)?;
        sheet.write_number_with_format(r, 5, row.fillet_count as f64, &cf).map_err(map_xlsx)?;
        sheet.write_number_with_format(r, 6, row.chamfer_count as f64, &cf).map_err(map_xlsx)?;
        sheet.write_number_with_format(r, 7, row.sphere_count as f64, &cf).map_err(map_xlsx)?;
        sheet.write_number_with_format(r, 8, row.freeform_count as f64, &cf).map_err(map_xlsx)?;
        sheet.write_number_with_format(r, 9, row.feature_total as f64, &cf).map_err(map_xlsx)?;
        sheet.write_number_with_format(r, 10, row.warning_count as f64, &cf).map_err(map_xlsx)?;
        sheet.write_string_with_format(r, 11, row.error.as_deref().unwrap_or(""), &cf).map_err(map_xlsx)?;
    }

    let tr = (sorted.len() + 1) as u32;
    sheet.write_string_with_format(tr, 1, "汇总", &total_fmt).map_err(map_xlsx)?;
    let sum = |f: fn(&FileSummary) -> usize| -> usize { sorted.iter().map(|r| f(r)).sum() };
    let totals = [
        (3, sum(|r| r.hole_count)),
        (4, sum(|r| r.boss_count)),
        (5, sum(|r| r.fillet_count)),
        (6, sum(|r| r.chamfer_count)),
        (7, sum(|r| r.sphere_count)),
        (8, sum(|r| r.freeform_count)),
        (9, sum(|r| r.feature_total)),
        (10, sum(|r| r.warning_count)),
    ];
    for (col, value) in totals {
        sheet.write_number_with_format(tr, col, value as f64, &total_fmt).map_err(map_xlsx)?;
    }

    sheet.set_freeze_panes(1, 0).map_err(map_xlsx)?;
    sheet.autofilter(0, 0, sorted.len() as u32, (headers.len() - 1) as u16).map_err(map_xlsx)?;
    sheet.set_column_width(0, 7).map_err(map_xlsx)?;
    sheet.set_column_width(1, 52).map_err(map_xlsx)?;
    sheet.set_column_width(2, 10).map_err(map_xlsx)?;
    for c in 3..=10 {
        sheet.set_column_width(c, 10).map_err(map_xlsx)?;
    }
    sheet.set_column_width(11, 40).map_err(map_xlsx)?;
    Ok(())
}

fn write_details(sheet: &mut Worksheet, rows: &[FeatureDetail]) -> Result<()> {
    let headers = ["文件", "实体", "特征类型", "尺寸", "深度", "出现次数", "面编号", "孔型", "置信度"];
    let hf = header_format();
    let cf = cell_format();
    for (col, name) in headers.iter().enumerate() {
        sheet.write_string_with_format(0, col as u16, *name, &hf).map_err(map_xlsx)?;
    }
    for (i, row) in rows.iter().enumerate() {
        let r = (i + 1) as u32;
        sheet.write_string_with_format(r, 0, row.file.to_string_lossy(), &cf).map_err(map_xlsx)?;
        sheet.write_string_with_format(r, 1, &row.body, &cf).map_err(map_xlsx)?;
        sheet.write_string_with_format(r, 2, row.kind.as_zh(), &cf).map_err(map_xlsx)?;
        sheet.write_number_with_format(r, 3, row.size, &cf).map_err(map_xlsx)?;
        sheet.write_number_with_format(r, 4, row.depth, &cf).map_err(map_xlsx)?;
        sheet.write_number_with_format(r, 5, row.count as f64, &cf).map_err(map_xlsx)?;
        let faces = row.faces.iter().map(usize::to_string).collect::<Vec<_>>().join(",");
        sheet.write_string_with_format(r, 6, &faces, &cf).map_err(map_xlsx)?;
        sheet.write_string_with_format(r, 7, row.hole_type.map(|h| h.as_zh()).unwrap_or(""), &cf).map_err(map_xlsx)?;
        sheet.write_string_with_format(r, 8, "候选/启发式", &cf).map_err(map_xlsx)?;
    }
    sheet.set_freeze_panes(1, 0).map_err(map_xlsx)?;
    sheet.autofilter(0, 0, rows.len() as u32, (headers.len() - 1) as u16).map_err(map_xlsx)?;
    sheet.set_column_width(0, 52).map_err(map_xlsx)?;
    sheet.set_column_width(1, 22).map_err(map_xlsx)?;
    sheet.set_column_width(2, 12).map_err(map_xlsx)?;
    sheet.set_column_width(3, 12).map_err(map_xlsx)?;
    sheet.set_column_width(4, 12).map_err(map_xlsx)?;
    sheet.set_column_width(5, 10).map_err(map_xlsx)?;
    sheet.set_column_width(6, 24).map_err(map_xlsx)?;
    sheet.set_column_width(7, 14).map_err(map_xlsx)?;
    sheet.set_column_width(8, 22).map_err(map_xlsx)?;
    Ok(())
}

/// Write the summary and detail sheets to an `.xlsx` workbook.
pub fn write_report(path: &Path, analyses: &[Analysis]) -> Result<()> {
    let mut workbook = Workbook::new();
    let summaries: Vec<FileSummary> = analyses.iter().map(|a| a.summary.clone()).collect();
    let details_rows: Vec<FeatureDetail> = analyses.iter().flat_map(|a| a.details.iter().cloned()).collect();
    {
        let summary = workbook.add_worksheet();
        summary.set_name("汇总").map_err(map_xlsx)?;
        write_summary(summary, &summaries)?;
    }
    {
        let details = workbook.add_worksheet();
        details.set_name("明细").map_err(map_xlsx)?;
        write_details(details, &details_rows)?;
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(Error::Io)?;
    }
    workbook.save(path).map_err(map_xlsx)?;
    Ok(())
}
