use std::collections::BTreeMap;

use oxiuml_sync::{Directives, StatementTarget, Target};
use oxiuml_syntax::{NodeName, SequenceDiagram};

use crate::{
    ElementKey, ElementKind, Layout,
    geom::{Doc, Rect},
    measure::TextMeasure,
    panel::{Color, Panel},
};

use super::common::{element, style};

mod notes;
mod place;
mod statements;
mod text;

type Boxes<'a> = BTreeMap<&'a NodeName, Rect<Doc>>;

pub(super) fn convert(
    model: &SequenceDiagram,
    directives: &Directives,
    previous: Option<&Layout>,
    measure: &impl TextMeasure,
    output: &mut Layout,
) {
    let (headers, panels, notes) = place::headers(model, directives, previous, measure, output);
    let (bodies, drawn) = statements::draw(&model.statements, notes, &headers, measure, output);
    for (p, panel) in model.participants.iter().zip(panels) {
        if let Some(&bounds) = headers.get(&p.name) {
            output.insert(element(
                ElementKey::Participant(p.name.clone()),
                ElementKind::Generic,
                bounds,
                panel,
            ));
        }
    }
    for p in &model.participants {
        if let Some(&bounds) = bodies.get(&p.name) {
            let mut panel = Panel {
                bg: Some(Color::Rgb {
                    r: 224,
                    g: 224,
                    b: 224,
                }),
                group: text::group(&p.name),
                ..text::sequence_panel(ElementKind::Generic)
            };
            style(&mut panel, directives, &Target::Lifeline(p.name.clone()));
            output.insert(element(
                ElementKey::Lifeline(p.name.clone()),
                ElementKind::Generic,
                bounds,
                panel,
            ));
        }
    }
    for mut e in drawn.into_iter().flatten() {
        let target = match e.key {
            ElementKey::Message(i) => StatementTarget::Message(i.0),
            ElementKey::Activation(i) => StatementTarget::Activation(i.0),
            ElementKey::Frame(i) => StatementTarget::Frame(i.0),
            ElementKey::Divider(i) => StatementTarget::Divider(i.0),
            ElementKey::Note(i) => StatementTarget::Note(i.0),
            _ => continue,
        };
        style(&mut e.panel, directives, &Target::Statement(target));
        output.insert(e);
    }
}
