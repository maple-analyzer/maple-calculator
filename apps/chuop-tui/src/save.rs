//! Writing the curve CSV to disk. The text itself comes from `chuop::export`.

use std::fs;
use std::io;
use std::path::Path;

use chuop::export::curve_csv;
use chuop::report::Report;

pub fn write_curve(report: &Report, path: &Path) -> io::Result<()> {
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, curve_csv(report))
}
