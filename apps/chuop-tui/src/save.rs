//! Writing files to disk. Their text comes from `chuop`: the figures from `chart`, the curve
//! CSV from `export`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use chuop::chart::Chart;
use chuop::export::curve_csv;
use chuop::report::Report;

/// Where the TUI saves its figures, under the folder it was started in.
pub const CHART_DIR: &str = "out";

fn write(path: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, text)
}

pub fn write_curve(report: &Report, path: &Path) -> io::Result<()> {
    write(path, &curve_csv(report))
}

/// Saves `chart` as `<CHART_DIR>/<name>.svg`; the path either way, for the message.
pub fn write_chart(chart: &Chart) -> Result<String, (String, io::Error)> {
    let path = PathBuf::from(CHART_DIR).join(format!("{}.svg", chart.name));
    let shown = path.display().to_string();
    match write(&path, &chart.svg) {
        Ok(()) => Ok(shown),
        Err(error) => Err((shown, error)),
    }
}
