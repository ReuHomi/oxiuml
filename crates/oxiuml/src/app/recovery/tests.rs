use oxiuml_diagram::{FixedMeasure, history::Direction};

use super::*;
use crate::app::files::{SaveError, SaveMode};

const DISK: &str = "classDiagram\nclass A\n";
const EDITED: &str = "classDiagram\nclass 한글\n";

fn edit(doc: &mut Document, code: &str) {
    let before = std::mem::replace(&mut doc.code, code.into());
    doc.record_code(&before);
}

/// Copy all unsaved code, then stop as a crash does: the folder stays as it is.
fn crash(mut recovery: Recovery, docs: &[Document]) {
    let now = Instant::now();
    recovery.update(docs, now);
    recovery.update(docs, now + DELAY);
    drop(recovery.sender);
    recovery.writer.join().unwrap();
}

fn count(dir: &Path) -> usize {
    fs::read_dir(dir).unwrap().count()
}

#[test]
fn unsaved_code_survives_repeated_crashes_and_can_be_undone() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("recovery");
    let path = temp.path().join("한글.mmd");
    fs::write(&path, DISK)?;
    let mut docs = [
        Document::open(1, path.clone())?,
        Document::new(2, String::new(), None),
        Document::new(3, DISK.into(), None),
    ];
    edit(&mut docs[0], EDITED);
    edit(&mut docs[1], DISK);
    crash(Recovery::start(dir.clone())?, &docs);
    assert_eq!(count(&dir), 2);

    // The second crash occurs before an answer to the prompt.
    crash(Recovery::start(dir.clone())?, &[]);
    let mut recovery = Recovery::start(dir.clone())?;
    let mut recovered = Vec::new();
    for (id, (old, record)) in (1..).zip(std::mem::take(&mut recovery.pending)) {
        let doc = Document::recover(id, record);
        recovery.adopt(&doc, old);
        recovered.push(doc);
    }
    assert_eq!(recovered.len(), 2);
    assert_eq!(recovered[0].file.as_ref(), Some(&path));
    assert_eq!(recovered[0].code, EDITED);
    assert!(recovered[0].dirty());
    assert_eq!(
        (&recovered[1].file, recovered[1].code.as_str()),
        (&None, DISK)
    );

    // The third crash occurs after the recovery, with no more edits.
    crash(recovery, &recovered);
    assert_eq!(Recovery::start(dir)?.pending.len(), 2);

    recovered[0].replay(Direction::Undo);
    assert_eq!(recovered[0].code, DISK);
    assert!(!recovered[0].dirty());
    Ok(())
}

#[test]
fn copies_follow_edits_and_go_after_a_save_or_a_close() -> Result<(), SaveError> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("recovery");
    let mut recovery = Recovery::start(dir.clone())?;
    let mut docs = vec![
        Document::new(1, String::new(), None),
        Document::new(2, String::new(), None),
    ];
    let now = Instant::now();
    assert_eq!(recovery.update(&docs, now), None);
    edit(&mut docs[0], DISK);
    edit(&mut docs[1], DISK);
    assert_eq!(recovery.update(&docs, now), Some(DELAY));
    // More edits do not move the time of the copy.
    edit(&mut docs[0], EDITED);
    assert_eq!(recovery.update(&docs, now + DELAY / 2), Some(DELAY / 2));
    assert_eq!(recovery.update(&docs, now + DELAY), None);
    assert!(
        recovery
            .entries
            .values()
            .all(|entry| entry.written.is_some())
    );

    docs[0].save(&temp.path().join("a.mmd"), &FixedMeasure, SaveMode::Check)?;
    docs.pop();
    recovery.update(&docs, now + DELAY);
    assert!(recovery.entries.is_empty());
    recovery.finish(&docs, true);
    assert_eq!(count(&dir), 0);
    Ok(())
}

#[test]
fn only_an_approved_exit_removes_copies_of_unsaved_code() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("recovery");
    let mut docs = [Document::new(1, String::new(), None)];
    edit(&mut docs[0], DISK);
    let mut recovery = Recovery::start(dir.clone())?;
    recovery.update(&docs, Instant::now());
    recovery.finish(&docs, false);

    // A copy without an answer stays, also after an approved exit.
    let mut recovery = Recovery::start(dir.clone())?;
    assert_eq!(recovery.pending[0].1.code, DISK);
    recovery.update(&docs, Instant::now());
    recovery.finish(&docs, true);
    assert_eq!(count(&dir), 1);

    let mut recovery = Recovery::start(dir.clone())?;
    recovery.discard();
    assert_eq!(count(&dir), 0);
    Ok(())
}

#[test]
fn recovered_code_does_not_overwrite_a_later_change_on_disk() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("a.mmd");
    fs::write(&path, DISK)?;
    let mut doc = Document::open(1, path.clone())?;
    edit(&mut doc, EDITED);
    let changed = "classDiagram\nclass B\n";
    for disk in [Some(changed), None] {
        match disk {
            Some(code) => fs::write(&path, code)?,
            None => fs::remove_file(&path)?,
        }
        let mut doc = Document::recover(2, doc.record());
        assert!(doc.dirty());
        assert!(matches!(
            doc.save(&path, &FixedMeasure, SaveMode::Check),
            Err(SaveError::ModifiedExternally)
        ));
        assert_eq!(doc.code, EDITED);
    }
    Ok(())
}

#[test]
fn start_ignores_saved_code_and_keeps_unreadable_copies() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path().join("recovery");
    let path = temp.path().join("a.mmd");
    fs::write(&path, DISK)?;
    let mut doc = Document::open(1, path.clone())?;
    edit(&mut doc, EDITED);
    crash(Recovery::start(dir.clone())?, &[doc]);
    fs::write(&path, EDITED)?;
    fs::write(dir.join("7.json"), "{")?;
    fs::write(dir.join(".tmpabc"), "partial")?;

    let recovery = Recovery::start(dir.clone())?;
    assert!(!recovery.is_pending());
    assert_eq!(recovery.next, 8);
    assert_eq!(count(&dir), 1);
    assert!(dir.join("7.json").exists());
    Ok(())
}

#[test]
fn recovery_replaces_the_clean_tab_for_the_same_file() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("a.mmd");
    fs::write(&path, DISK)?;
    let mut edited = Document::open(5, path.clone())?;
    edit(&mut edited, EDITED);
    let mut docs = vec![
        Document::open(1, path)?,
        Document::new(2, DISK.into(), None),
    ];
    let mut active = 1;
    show(
        &mut docs,
        &mut active,
        Document::recover(3, edited.record()),
    );
    assert_eq!((docs.len(), active, docs[0].id), (2, 0, 3));
    // A tab with unsaved code is never replaced.
    show(
        &mut docs,
        &mut active,
        Document::recover(4, edited.record()),
    );
    assert_eq!((docs.len(), active, docs[0].id), (3, 2, 3));
    Ok(())
}
