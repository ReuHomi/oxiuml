use super::*;
use oxiuml_diagram::panel::{Color, UmletColor};

#[test]
fn ox02_save_does_not_overwrite_external_change() -> Result<(), SaveError> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("external.mmd");
    let original = "classDiagram\nclass A\n";
    let external = b"classDiagram\nclass B\n";
    let edited = "classDiagram\nclass C\n";
    std::fs::write(&path, original)?;
    let mut doc = Document::open(1, path.clone())?;
    doc.code = edited.into();
    doc.record_code(original);
    let history = doc.history.clone();
    std::fs::write(&path, external)?;

    let result = doc.save(&path, &FixedMeasure, SaveMode::Check);

    assert_eq!(std::fs::read(&path)?.as_slice(), external);
    assert!(matches!(result, Err(SaveError::ModifiedExternally)));
    assert_eq!(doc.code, edited);
    assert!(doc.dirty());
    assert_eq!(doc.history, history);
    Ok(())
}

#[test]
fn ox02_saves_unchanged_file_and_refreshes_snapshot_after_overwrite() -> Result<(), SaveError> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("unchanged.mmd");
    let code = "classDiagram\nclass A\n";
    std::fs::write(&path, "\u{feff}classDiagram\r\nclass A\r\n")?;
    let mut doc = Document::open(1, path.clone())?;
    doc.save(&path, &FixedMeasure, SaveMode::Check)?;
    assert_eq!(std::fs::read_to_string(&path)?, code);

    // A raw-byte change still counts when normalized source would look the same.
    std::fs::write(&path, "classDiagram\r\nclass A\r\n")?;
    assert!(matches!(
        doc.save(&path, &FixedMeasure, SaveMode::Check),
        Err(SaveError::ModifiedExternally)
    ));
    doc.save(&path, &FixedMeasure, SaveMode::Overwrite)?;
    doc.save(&path, &FixedMeasure, SaveMode::Check)?;
    assert_eq!(std::fs::read_to_string(&path)?, code);
    Ok(())
}

#[test]
fn save_maps_each_selection_endpoint_to_the_same_source_text() -> Result<(), SaveError> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("caret.mmd");
    let code = "classDiagram\nclass 한국\nclass A\n";
    let mut doc = Document::new(1, code.into(), None);
    doc.accept(result(1, 1, code), &FixedMeasure);
    let token = "class A";
    let index = |text: &str| text[..text.find(token).unwrap()].chars().count();
    doc.cursor = Some([index(code) + 2, 5]);
    doc.save(&path, &FixedMeasure, SaveMode::Check)?;
    assert_eq!(doc.cursor, Some([index(&doc.code) + 2, 5]));
    assert_eq!(std::fs::read_to_string(path)?, doc.code);
    assert!(!doc.dirty());
    Ok(())
}

#[test]
fn save_invalidates_queued_results_but_never_pins_stale_canvas() -> Result<(), SaveError> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("race.mmd");
    let code = "classDiagram\nclass A\n";
    let mut doc = Document::new(1, code.into(), None);
    doc.accept(result(1, 1, code), &FixedMeasure);
    let queued = result(1, 1, code);
    doc.save(&path, &FixedMeasure, SaveMode::Check)?;
    assert!(doc.current_directives().is_some());
    doc.accept(queued, &FixedMeasure);
    assert!(
        doc.current_directives()
            .unwrap()
            .layout
            .contains_key(&NodeName::from("A"))
    );
    let before = std::mem::replace(&mut doc.code, "classDiagram\nclass B\n".into());
    doc.record_code(&before);
    doc.save(&path, &FixedMeasure, SaveMode::Check)?;
    assert_eq!(std::fs::read_to_string(path)?, "classDiagram\nclass B\n");
    assert!(!doc.dirty());
    Ok(())
}

#[test]
fn save_pins_retained_size_and_unwritten_style_without_redrawing() -> Result<(), SaveError> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("size.mmd");
    let code = "classDiagram\nclass A {\n+aReallyLongMemberName\n}\nclass B\n";
    let mut doc = Document::new(1, code.into(), None);
    doc.accept(result(1, 1, code), &FixedMeasure);
    doc.code = "classDiagram\nclass A\nclass B\n".into();
    doc.record_code(code);
    doc.accept(result(1, 2, &doc.code), &FixedMeasure);
    let key = oxiuml_diagram::ElementKey::Class(NodeName::from("A"));
    let mut element = doc.canvas.displayed().get(&key).unwrap().clone();
    element.panel.bg = Some(Color::Named(UmletColor::Red));
    doc.canvas.insert(element);
    let shown = doc.canvas.displayed().elements().to_vec();
    let auto = oxiuml_diagram::layout(
        &parse(&doc.code).diagram.unwrap(),
        &Directives::default(),
        None,
        &FixedMeasure,
    );
    assert!(shown[0].bounds.size.width > auto.get(&key).unwrap().bounds.size.width);
    doc.save(&path, &FixedMeasure, SaveMode::Check)?;
    assert!(doc.code.contains("%% @size A "));
    assert!(doc.code.contains("style A fill:red"));
    assert_eq!(doc.code.matches("%% @layout ").count(), 2);
    assert_eq!(shown, doc.canvas.displayed().elements());
    assert!(!doc.dirty());
    let saved = std::fs::read_to_string(path)?;
    let mut fresh = Document::new(2, saved.clone(), None);
    fresh.accept(result(2, 1, &saved), &FixedMeasure);
    assert_eq!(fresh.canvas.displayed().elements(), shown);
    Ok(())
}

#[test]
fn save_persists_a_bent_class_route_but_not_a_manual_element() -> Result<(), SaveError> {
    use oxiuml_diagram::{
        Element, ElementKey, ElementKind,
        geom::{Rect, RelPoint},
        panel::Panel,
    };

    let dir = tempfile::tempdir()?;
    let path = dir.path().join("route.mmd");
    let code = "classDiagram\nclass A\nclass B\nA --> B\n";
    let mut doc = Document::new(1, code.into(), None);
    doc.accept(result(1, 1, code), &FixedMeasure);
    let relation = doc
        .canvas
        .displayed()
        .elements()
        .iter()
        .find(|e| matches!(e.key, ElementKey::Relation(_)))
        .unwrap();
    let key = relation.key.clone();
    let bounds = relation.bounds;
    doc.canvas.edit(&Effect::InsertRelationPoint {
        key: key.clone(),
        index: 1,
        at: RelPoint::new(
            f64::from(bounds.origin.x) + 23.0,
            f64::from(bounds.origin.y) + 40.0,
        ),
    });
    doc.canvas.insert(Element {
        key: ElementKey::Manual(1),
        kind: ElementKind::Note,
        bounds: Rect::new(1, 2, 30, 30),
        panel: Panel::default(),
        points: Vec::new(),
    });
    let shown = doc.canvas.displayed().get(&key).unwrap().clone();
    doc.save(&path, &FixedMeasure, SaveMode::Check)?;
    assert!(doc.code.contains("%% @route A B "));
    assert_eq!(doc.canvas.displayed().get(&key), Some(&shown));
    assert_eq!(doc.canvas.canvas_only_edits(), []);
    assert!(doc.canvas.has_canvas_only_edits());
    let saved = std::fs::read_to_string(path)?;
    let mut fresh = Document::new(2, saved.clone(), None);
    fresh.accept(result(2, 1, &saved), &FixedMeasure);
    assert_eq!(fresh.canvas.displayed().get(&key), Some(&shown));
    assert!(
        fresh
            .canvas
            .displayed()
            .get(&ElementKey::Manual(1))
            .is_none()
    );
    Ok(())
}

#[test]
fn added_pins_over_five_mib_cannot_modify_editor_or_target() -> Result<(), SaveError> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("limit.mmd");
    std::fs::write(&path, "existing")?;
    let prefix = "classDiagram\nclass A\n%% ";
    let code = format!("{prefix}{}", "-".repeat(MAX_BYTES - prefix.len()));
    let mut doc = Document::new(1, code.clone(), None);
    doc.accept(result(1, 1, &code), &FixedMeasure);
    doc.cursor = Some([code.len(); 2]);
    let generation = doc.generation;
    let canvas = doc.canvas.clone();
    let error = doc.save(&path, &FixedMeasure, SaveMode::Check).unwrap_err();
    assert!(matches!(
        error,
        SaveError::Io(error) if error.kind() == std::io::ErrorKind::FileTooLarge
    ));
    assert_eq!(std::fs::read_to_string(path)?, "existing");
    assert_eq!(doc.code, code);
    assert_eq!(doc.canvas, canvas);
    assert_eq!(doc.cursor, Some([code.len(); 2]));
    assert_eq!(doc.generation, generation);
    assert!(!doc.history.can_undo());
    Ok(())
}
