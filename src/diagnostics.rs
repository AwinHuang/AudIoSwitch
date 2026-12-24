use crate::worker::Update;
use audioswitch::profile::*;
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
};

const LIMIT: u64 = 512 * 1024;

pub fn log(path: &Path, result: &Update, selected: Option<&Profile>) -> io::Result<()> {
    let after = result
        .snapshot
        .as_ref()
        .ok()
        .map(|snapshot| status(selected, snapshot));
    let failed = result.errors.each_ref().map(Option::is_some);
    let line = format!(
        "+{}ms #{} {} plan(Out,In)={:?} errors={failed:?} readback={after:?}\n",
        result.elapsed.as_millis(),
        result.generation,
        if result.applied { "Apply" } else { "Refresh" },
        result.plan
    );
    append(&path.with_extension("log"), &line)
}

fn append(path: &Path, line: &str) -> io::Result<()> {
    if fs::metadata(path).is_ok_and(|m| m.len() + line.len() as u64 > LIMIT) {
        fs::rename(path, path.with_extension("log.1"))?;
    }
    OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)?
        .write_all(line.as_bytes())
}

#[cfg(windows)]
#[test]
fn read_only_log_reports_failure_and_preserves_content() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("AudIoSwitch.log");
    append(&path, "original")?;
    let original = path.metadata()?.permissions();
    let mut locked = original.clone();
    locked.set_readonly(true);
    fs::set_permissions(&path, locked)?;
    let result = append(&path, "another apply");
    fs::set_permissions(&path, original)?;
    assert!(result.is_err());
    assert_eq!(fs::read_to_string(path)?, "original");
    Ok(())
}

#[test]
fn log_rotation_keeps_only_one_previous_file() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let p = dir.path().join("app.log");
    for i in 0..3 {
        append(&p, &i.to_string().repeat(LIMIT as usize))?;
    }
    assert_eq!(
        fs::read_to_string(p.with_extension("log.1"))?,
        "1".repeat(LIMIT as usize)
    );
    assert_eq!(fs::read_dir(dir.path())?.count(), 2);
    Ok(())
}
