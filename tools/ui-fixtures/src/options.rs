//! The arguments of the command line.

use std::path::PathBuf;

const USAGE: &str = "usage: ui-fixtures (record | check) <cases dir> [--chromium <path>] [--only <substring>] [--strict]";

pub struct Options {
    /// Compares the fixtures with new recordings instead of writing them.
    pub check: bool,
    pub cases: PathBuf,
    pub chromium: PathBuf,
    /// Takes only the cases whose path below `cases` contains this.
    pub only: Option<String>,
    /// Refuses to record if this crate rejects a case.
    pub strict: bool,
}

impl Options {
    /// Reads the arguments after the name of the program.
    pub fn read(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
        let check = match args.next().as_deref() {
            Some("record") => false,
            Some("check") => true,
            _ => return Err(USAGE.into()),
        };
        let mut options = Options {
            check,
            cases: PathBuf::new(),
            chromium: PathBuf::from("chromium"),
            only: None,
            strict: false,
        };
        let mut cases = None;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--chromium" => options.chromium = args.next().ok_or(USAGE)?.into(),
                "--only" => options.only = Some(args.next().ok_or(USAGE)?),
                "--strict" => options.strict = true,
                _ if cases.is_none() && !arg.starts_with("--") => cases = Some(PathBuf::from(arg)),
                _ => return Err(USAGE.into()),
            }
        }
        options.cases = cases.ok_or(USAGE)?;
        Ok(options)
    }
}
