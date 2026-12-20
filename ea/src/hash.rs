//! SHA-256, of bytes in hand and of a file read in pieces, and MD5 beside it for a source that gives one.

use sha2::{Digest, Sha256};
use std::path::Path;

/// Bytes as lowercase hex.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// True when `text` is a SHA-256 as the books write it: 64 lowercase hex characters.
pub fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

/// The SHA-256 of bytes in hand, in lowercase hex.
pub fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// A file's size and its SHA-256 in lowercase hex. The file is read in pieces, never whole, so a
/// data file of many gigabytes takes no more memory than a small one.
pub fn file_sha256(path: &Path) -> std::io::Result<(u64, String)> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let size = std::io::copy(&mut file, &mut hasher)?;
    Ok((size, hex(&hasher.finalize())))
}

/// A file's size, its SHA-256 and, when asked, its MD5, each in lowercase hex, from one read.
pub fn file_sums(path: &Path, with_md5: bool) -> std::io::Result<(u64, String, Option<String>)> {
    /// Feeds what is written to both digests.
    struct Both(Sha256, Option<md5::Md5>);
    impl std::io::Write for Both {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.update(bytes);
            if let Some(md5) = &mut self.1 {
                md5.update(bytes);
            }
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut file = std::fs::File::open(path)?;
    let mut both = Both(Sha256::new(), with_md5.then(md5::Md5::new));
    let size = std::io::copy(&mut file, &mut both)?;
    Ok((size, hex(&both.0.finalize()), both.1.map(|md5| hex(&md5.finalize()))))
}

/// True when `text` is an MD5 as the books write it: 32 lowercase hex characters.
pub fn is_md5(text: &str) -> bool {
    text.len() == 32 && text.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}
