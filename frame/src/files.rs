//! Writing a file through a temporary one in the same folder, and whether a file's text differs.

use std::io;
use std::path::Path;

/// Writes `text` through a temporary file `.{name}{tag}` in the same folder, keeping the permissions the file had, then
/// renames it into place, so that a reader never meets half a file. The temporary file is removed when a step fails.
pub fn write_atomic(target: &Path, text: &str, tag: &str) -> io::Result<()> {
    let name = target.file_name().and_then(|name| name.to_str()).unwrap_or("file");
    let temporary = target.with_file_name(format!(".{name}{tag}"));
    let written = std::fs::write(&temporary, text)
        .and_then(|()| match std::fs::metadata(target) {
            Ok(there) => std::fs::set_permissions(&temporary, there.permissions()),
            Err(_) => Ok(()),
        })
        .and_then(|()| std::fs::rename(&temporary, target));
    if written.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    written
}

/// Whether the file's text differs from `text`. A file that does not read differs.
pub fn differs(target: &Path, text: &str) -> bool {
    std::fs::read_to_string(target).map(|now| now != text).unwrap_or(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("frame-files-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn write_atomic_replaces_the_text_keeps_permissions_and_leaves_nothing_behind() {
        let root = scratch("atomic");
        let target = root.join("t.md");
        fs::write(&target, "old\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();
        }
        write_atomic(&target, "new\n", ".tag").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "new\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&target).unwrap().permissions().mode() & 0o777, 0o640);
        }
        let names: Vec<String> = fs::read_dir(&root).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        assert_eq!(names, ["t.md"]);
        write_atomic(&root.join("fresh.md"), "z", ".tag").unwrap();
        assert_eq!(fs::read_to_string(root.join("fresh.md")).unwrap(), "z");
        // A target that cannot be replaced fails and leaves no temporary file.
        let blocked = root.join("dir");
        fs::create_dir(&blocked).unwrap();
        fs::write(blocked.join("inner"), "").unwrap();
        assert!(write_atomic(&blocked, "x", ".tag").is_err());
        assert!(!root.join(".dir.tag").exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn differs_when_the_text_differs_or_the_file_does_not_read() {
        let root = scratch("differs");
        let target = root.join("t.md");
        assert!(differs(&target, ""));
        fs::write(&target, "same\n").unwrap();
        assert!(!differs(&target, "same\n"));
        assert!(differs(&target, "other\n"));
        fs::remove_dir_all(&root).unwrap();
    }
}
