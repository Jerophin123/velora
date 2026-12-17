use std::path::{Path, PathBuf};

use velora_domain::{AttachmentId, DraftId, MessageId};

use crate::{Result, StorageError};

/// Message and attachment files. Names come from internal identifiers, never from mail content.
#[derive(Debug, Clone)]
pub struct FileStore {
    root: PathBuf,
}

impl FileStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// The complete message as received, spread over folders by the end of its random identifier.
    pub fn message(&self, id: &MessageId) -> PathBuf {
        let name = id.as_str();
        let shard = name.get(name.len().saturating_sub(2)..).unwrap_or("00");
        self.root.join("messages").join(shard).join(format!("{name}.eml"))
    }

    pub fn draft_attachment(&self, id: &AttachmentId) -> PathBuf {
        self.root.join("drafts").join(id.as_str())
    }

    /// The finished message waiting to be sent. Retries send these exact bytes.
    pub fn outgoing(&self, id: &DraftId) -> PathBuf {
        self.root.join("outbox").join(format!("{id}.eml"))
    }

    /// Writes through a temporary file, so a crash never leaves a partial one behind.
    pub async fn write(&self, path: &Path, contents: &[u8]) -> Result<()> {
        let parent = path.parent().unwrap_or(&self.root);
        let partial = path.with_extension("partial");
        let write = async {
            tokio::fs::create_dir_all(parent).await?;
            tokio::fs::write(&partial, contents).await?;
            tokio::fs::rename(&partial, path).await
        };
        write.await.map_err(|source| StorageError::File { path: path.to_owned(), source })
    }

    pub async fn read(&self, path: &Path) -> Result<Vec<u8>> {
        tokio::fs::read(path)
            .await
            .map_err(|source| StorageError::File { path: path.to_owned(), source })
    }

    /// Deletes a file. One that is already gone counts as deleted.
    pub async fn remove(&self, path: &Path) {
        if let Err(error) = tokio::fs::remove_file(path).await
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%error, "could not delete a stored file");
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Message files whose message is not in `known`. They may be new ones, so look again before
    /// deleting them.
    pub async fn orphans(&self, known: &std::collections::HashSet<String>) -> Vec<MessageId> {
        let mut orphans = Vec::new();
        let Ok(mut shards) = tokio::fs::read_dir(self.root.join("messages")).await else {
            return orphans;
        };
        while let Ok(Some(shard)) = shards.next_entry().await {
            let Ok(mut files) = tokio::fs::read_dir(shard.path()).await else { continue };
            while let Ok(Some(file)) = files.next_entry().await {
                let path = file.path();
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
                if !known.contains(stem) {
                    orphans.push(stem.to_owned().into());
                }
            }
        }
        orphans
    }
}

/// Makes a name from an email safe to use as a file name on every platform.
pub fn safe_file_name(name: &str) -> String {
    const RESERVED: [&str; 6] = ["con", "prn", "aux", "nul", "com", "lpt"];
    // Bidirectional controls can make `exe.pdf` out of `fdp.exe`.
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
    };
    let mut safe: String = name
        .chars()
        .filter(|&c| !hidden(c))
        .map(|c| if r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect();
    safe = safe.trim_matches(|c: char| c == '.' || c.is_whitespace()).to_owned();
    let stem = safe.split('.').next().unwrap_or_default().to_lowercase();
    let device = RESERVED.iter().any(|reserved| {
        stem == *reserved
            || (reserved.len() == 3
                && matches!(*reserved, "com" | "lpt")
                && stem
                    .strip_prefix(reserved)
                    .is_some_and(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit())))
    });
    if device {
        safe.insert(0, '_');
    }
    if safe.is_empty() {
        return "attachment".to_owned();
    }
    // Keep the extension when shortening.
    const MAX: usize = 120;
    if safe.chars().count() > MAX {
        let extension = safe.rsplit_once('.').map(|(_, e)| e.to_owned()).filter(|e| e.len() <= 10);
        let keep = MAX - extension.as_ref().map_or(0, |e| e.len() + 1);
        safe = safe.chars().take(keep).collect();
        if let Some(extension) = extension {
            safe = format!("{safe}.{extension}");
        }
    }
    safe
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_cannot_escape_or_deceive() {
        assert_eq!(safe_file_name("../../etc/passwd"), "_.._etc_passwd");
        assert_eq!(safe_file_name(r"C:\Windows\x.exe"), "C__Windows_x.exe");
        assert_eq!(safe_file_name("invoice\u{202e}fdp.exe"), "invoicefdp.exe");
        assert_eq!(safe_file_name("NUL.txt"), "_NUL.txt");
        assert_eq!(safe_file_name("com1"), "_com1");
        assert_eq!(safe_file_name("commerce.pdf"), "commerce.pdf");
        assert_eq!(safe_file_name(" ... "), "attachment");
        let long = safe_file_name(&format!("{}.pdf", "x".repeat(400)));
        assert!(long.len() <= 120 && long.ends_with(".pdf"));
    }
}
