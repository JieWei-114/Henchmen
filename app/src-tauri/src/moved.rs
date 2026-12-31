//! Until 0.4.0 this app was called Slave, and kept its data under that name. The first start under
//! the new one takes a copy of it over. The old folder stays as it is: it is the way back.

use std::path::Path;

/// By which macOS knew it then: the name of its data folder.
const OLD: &str = "dev.vey.slave.next";

/// Brings the old data to `data`, unless there is some already. All of it or nothing.
pub fn take_over(data: &Path) -> Result<(), String> {
    let old = data.with_file_name(OLD);
    if data.join("henchmen.db").exists() || !old.join("slave.db").exists() {
        return Ok(());
    }
    // while the old one runs its data is only half written; held until the copy is done
    let _only = crate::runtime::only_one(&old)
        .map_err(|_| "Slave, its old name, is still open. Close it, then open Henchmen.")?;
    let part = data.with_extension("part");
    let copied = copy(&old, &part)
        .and_then(|()| {
            for end in ["", "-wal", "-shm"] {
                let from = part.join(format!("slave.db{end}"));
                if from.exists() {
                    std::fs::rename(from, part.join(format!("henchmen.db{end}")))?;
                }
            }
            new_word(&part.join("config.json"))
        })
        .and_then(|()| {
            // a start that got no further than its lock
            let _ = std::fs::remove_file(data.join("lock"));
            std::fs::rename(&part, data)
        });
    copied.map_err(|e| {
        let _ = std::fs::remove_dir_all(&part);
        format!("Your data could not be brought over from Slave, its old name: {e}. Nothing was lost: it is still in {}", old.display())
    })
}

/// The name among the words that dictation listens for.
fn new_word(config: &Path) -> std::io::Result<()> {
    let Ok(text) = std::fs::read_to_string(config) else { return Ok(()) };
    let Ok(mut all) = serde_json::from_str::<serde_json::Value>(&text) else { return Ok(()) };
    let Some(words) = all.pointer_mut("/voice/words") else { return Ok(()) };
    let Some(told) = words.as_str() else { return Ok(()) };
    let told: Vec<&str> =
        told.split(", ").map(|w| if w == "Slave" { "Henchmen" } else { w }).collect();
    *words = told.join(", ").into();
    std::fs::write(config, serde_json::to_vec_pretty(&all)?)
}

/// Links stay links: the studio's Python is one. Sockets of what ran are left out.
fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    if to.exists() {
        std::fs::remove_dir_all(to)?;
    }
    std::fs::create_dir_all(to)?;
    std::fs::set_permissions(to, std::fs::metadata(from)?.permissions())?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let (kind, target) = (entry.file_type()?, to.join(entry.file_name()));
        if kind.is_symlink() {
            std::os::unix::fs::symlink(std::fs::read_link(entry.path())?, target)?;
        } else if kind.is_dir() {
            copy(&entry.path(), &target)?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn old_data(home: &Path) -> std::path::PathBuf {
        let old = home.join(OLD);
        std::fs::create_dir_all(old.join("studio/env/bin")).unwrap();
        std::os::unix::fs::symlink("/usr/bin/true", old.join("studio/env/bin/python")).unwrap();
        std::fs::write(old.join("config.json"), r#"{"voice":{"words":"Slave, Conduit"},"mine":1}"#)
            .unwrap();
        old
    }

    #[test]
    fn data_under_the_old_name_is_taken_over_once_and_the_old_stays() {
        let home = tempfile::tempdir().unwrap();
        let (old, new) = (old_data(home.path()), home.path().join("dev.vey.henchmen"));
        // still open, so what it says last is only in the file beside it
        let db = rusqlite::Connection::open(old.join("slave.db")).unwrap();
        db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE t(x); INSERT INTO t VALUES (7);")
            .unwrap();
        assert!(old.join("slave.db-wal").exists());

        take_over(&new).unwrap();

        let read = |at: std::path::PathBuf| -> i64 {
            rusqlite::Connection::open(at)
                .unwrap()
                .query_row("SELECT x FROM t", [], |r| r.get(0))
                .unwrap()
        };
        assert_eq!(read(new.join("henchmen.db")), 7);
        assert!(new.join("studio/env/bin/python").is_symlink());
        let config = std::fs::read_to_string(new.join("config.json")).unwrap();
        assert!(config.contains("Henchmen, Conduit") && config.contains("mine"), "{config}");
        assert_eq!(read(old.join("slave.db")), 7);

        // what is done under the new name is not put back to the old
        std::fs::write(new.join("config.json"), "{}").unwrap();
        take_over(&new).unwrap();
        assert_eq!(std::fs::read_to_string(new.join("config.json")).unwrap(), "{}");
    }

    #[test]
    fn nothing_is_taken_while_the_old_one_is_open() {
        let home = tempfile::tempdir().unwrap();
        let (old, new) = (old_data(home.path()), home.path().join("dev.vey.henchmen"));
        std::fs::write(old.join("slave.db"), "").unwrap();
        let open = crate::runtime::only_one(&old).unwrap();

        assert!(take_over(&new).unwrap_err().contains("still open"));
        assert!(!new.exists());

        drop(open);
        take_over(&new).unwrap();
        assert!(new.join("henchmen.db").exists());
    }
}
