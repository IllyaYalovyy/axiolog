//! Portable Markdown links from journal/ to assets/.
use super::Journal;
use anyhow::{Context as _, Result, ensure};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tempfile::{NamedTempFile, TempPath};

impl Journal {
    /// Copy selected files into the vault and return links in selection order.
    ///
    /// # Errors
    /// Returns an error for inaccessible files, invalid names or unsafe destinations.
    pub fn attach(&self, sources: &[PathBuf]) -> Result<Vec<String>> {
        let assets = self.directory.with_file_name("assets");
        fs::create_dir_all(&assets)?;
        ensure!(
            assets.symlink_metadata()?.is_dir(),
            "Use a real directory for assets."
        );
        let staged = sources
            .iter()
            .map(|source| {
                let name = source
                    .file_name()
                    .and_then(|s| s.to_str())
                    .context("Invalid attachment name")?;
                ensure!(!name.contains(char::is_control), "Invalid attachment name");
                ensure!(source.is_file(), "Select a regular file for {name}");
                let mut input = fs::File::open(source)?;
                let mut output = NamedTempFile::new_in(&assets)?;
                io::copy(&mut input, &mut output)?;
                output.as_file().sync_all()?;
                Ok((name, output.into_temp_path()))
            })
            .collect::<Result<Vec<_>>>()?;
        staged
            .into_iter()
            .map(|(name, temp)| store(&assets, name, temp))
            .collect()
    }
}

fn store(assets: &Path, name: &str, mut temp: TempPath) -> Result<String> {
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .context("Invalid attachment name")?;
    let extension = &name[stem.len()..];
    let mut candidate = name.to_owned();
    let mut number = 1;
    loop {
        match temp.persist_noclobber(assets.join(&candidate)) {
            Ok(()) => return Ok(link(&candidate, extension)),
            Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
                temp = error.path;
                number += 1;
                candidate = format!("{stem}-{number}{extension}");
            }
            Err(error) => return Err(error.error.into()),
        }
    }
}

fn link(name: &str, extension: &str) -> String {
    const ESCAPE: &percent_encoding::AsciiSet = &NON_ALPHANUMERIC
        .remove(b'.')
        .remove(b'-')
        .remove(b'_')
        .remove(b'~');
    let prefix = match extension.to_ascii_lowercase().as_str() {
        ".png" | ".jpg" | ".jpeg" | ".gif" | ".webp" | ".svg" | ".bmp" | ".ico" | ".tif"
        | ".tiff" => "!",
        _ => "",
    };
    let mut label = String::new();
    for c in name.chars() {
        if "\\[]#*`_<>|&".contains(c) {
            label.push('\\');
        }
        label.push(c);
    }
    let encoded = utf8_percent_encode(name, ESCAPE);
    format!("{prefix}[{label}](../assets/{encoded})")
}
