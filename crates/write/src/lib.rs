use std::{
    fmt, fs, io,
    path::{Component, Path},
};

use sany_core::{Config, File};

#[derive(Debug, PartialEq, Eq)]
pub struct WriteError(String);

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for WriteError {}

pub fn with_manifest(config: &Config, mut files: Vec<File>) -> Result<Vec<File>, WriteError> {
    let version =
        sany_core::template_version(&config.template).map_err(|e| WriteError(e.to_string()))?;
    let body = serde_norway::to_string(config).map_err(|e| WriteError(e.to_string()))?;
    files.push(File {
        path: "sany.yaml".to_string(),
        content: format!("# template: {}@{version}\n{body}", config.template).into_bytes(),
        executable: false,
    });
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

pub fn write_project(target: &Path, files: &[File]) -> Result<(), WriteError> {
    let existed = target.exists();
    if existed && !is_empty_dir(target) {
        return Err(WriteError(format!(
            "{} exists and is not an empty directory",
            target.display()
        )));
    }
    write_files(target, files).map_err(|e| {
        let _ = fs::remove_dir_all(target);
        if existed {
            let _ = fs::create_dir(target);
        }
        WriteError(format!("cannot write {}: {e}", target.display()))
    })
}

fn is_empty_dir(path: &Path) -> bool {
    fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none())
}

fn write_files(target: &Path, files: &[File]) -> io::Result<()> {
    for file in files {
        let relative = Path::new(&file.path);
        if !relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        {
            return Err(io::Error::other(format!("unsafe path {}", file.path)));
        }
        let path = target.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&path, &file.content)?;
        if file.executable {
            make_executable(&path)?;
        }
    }
    Ok(())
}

#[cfg(unix)]
fn make_executable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = fs::metadata(path)?.permissions();
    let mode = permissions.mode();
    permissions.set_mode(mode | (mode & 0o444) >> 2);
    fs::set_permissions(path, permissions)
}

#[cfg(not(unix))]
fn make_executable(_: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    #[test]
    fn only_executable_files_get_the_executable_bit() {
        let dir = std::env::temp_dir().join(format!("sany-exec-{}", std::process::id()));
        let files = [("run.sh", true), ("plain.txt", false)].map(|(path, executable)| File {
            path: path.to_string(),
            content: b"x".to_vec(),
            executable,
        });
        write_files(&dir, &files).unwrap();
        let mode = |p: &str| fs::metadata(dir.join(p)).unwrap().permissions().mode();
        assert_ne!(mode("run.sh") & 0o100, 0);
        assert_eq!(mode("plain.txt") & 0o111, 0);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_failed_write_removes_only_what_the_run_wrote() {
        let dir = std::env::temp_dir().join(format!("sany-cleanup-{}", std::process::id()));
        let files = ["a", "a/b"].map(|path| File {
            path: path.to_string(),
            content: b"x".to_vec(),
            executable: false,
        });
        let fresh = dir.join("parent/fresh");
        assert!(write_project(&fresh, &files).is_err());
        assert!(!fresh.exists());
        assert!(dir.join("parent").is_dir());
        let empty = dir.join("empty");
        fs::create_dir_all(&empty).unwrap();
        assert!(write_project(&empty, &files).is_err());
        assert!(is_empty_dir(&empty));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_non_empty_directory_is_refused_and_left_alone() {
        let dir = std::env::temp_dir().join(format!("sany-refuse-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("keep.txt"), "mine").unwrap();
        let files = [File {
            path: "a".to_string(),
            content: b"x".to_vec(),
            executable: false,
        }];
        assert!(write_project(&dir, &files).is_err());
        assert_eq!(fs::read_to_string(dir.join("keep.txt")).unwrap(), "mine");
        assert!(!dir.join("a").exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
