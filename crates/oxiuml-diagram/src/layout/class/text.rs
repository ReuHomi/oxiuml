use oxiuml_syntax::{Class, MemberKind, NodeName, Relation, RelationEnd, RelationLine};

use crate::{
    ElementKind,
    panel::{ArrowEnd, Format, Line, LineStyle, Panel},
};

fn generics(text: &str) -> String {
    let mut chars = text.chars().peekable();
    let mut depth = 0usize;
    let mut converted = String::with_capacity(text.len());
    while let Some(ch) = chars.next() {
        converted.push(if ch != '~' {
            ch
        } else if depth > 0
            && !chars
                .peek()
                .is_some_and(|c| c.is_alphanumeric() || *c == '_')
        {
            depth -= 1;
            '>'
        } else {
            depth = depth.saturating_add(1);
            '<'
        });
    }
    converted
}

fn member(text: &str) -> Line {
    let (core, format) = if let Some(core) = text.strip_suffix('$') {
        (
            core.trim(),
            Format {
                underline: true,
                ..Format::default()
            },
        )
    } else if let Some(core) = text.strip_suffix('*') {
        (
            core.trim(),
            Format {
                italic: true,
                ..Format::default()
            },
        )
    } else {
        (text, Format::default())
    };
    let body = if let Some(core) = core.strip_prefix('~') {
        format!("~{}", generics(core))
    } else {
        generics(core)
    };
    Line::Text { text: body, format }
}

pub(super) fn class_panel(class: &Class) -> Panel {
    let mut panel = Panel::for_kind(ElementKind::Class);
    panel.lines.extend(
        class
            .annotations
            .iter()
            .map(|s| Line::plain(format!("«{s}»"))),
    );
    let text = class.generic.as_ref().map_or_else(
        || class.label.clone(),
        |g| format!("{}<{}>", class.label, generics(g)),
    );
    panel.lines.push(Line::Text {
        text,
        format: Format {
            bold: true,
            ..Format::default()
        },
    });
    // Mermaid also lists an in-body `<<interface>>` line as a member. The
    // original drew it twice (title and member list); draw it once.
    let members: Vec<_> = class
        .members
        .iter()
        .filter(|m| !is_annotation_line(&m.text, &class.annotations))
        .collect();
    if !members.is_empty() {
        for kind in [MemberKind::Field, MemberKind::Method] {
            panel.lines.push(Line::Separator(LineStyle::Solid));
            panel.lines.extend(
                members
                    .iter()
                    .filter(|m| m.kind == kind)
                    .map(|m| member(&m.text)),
            );
        }
    }
    panel
}

/// True when `text` is `<<name>>` and `name` is one of the class annotations.
fn is_annotation_line(text: &str, annotations: &[String]) -> bool {
    text.trim()
        .strip_prefix("<<")
        .and_then(|rest| rest.strip_suffix(">>"))
        .is_some_and(|name| annotations.iter().any(|a| a == name.trim()))
}

fn end_mark(end: RelationEnd) -> ArrowEnd {
    match end {
        RelationEnd::None => ArrowEnd::None,
        RelationEnd::Extension => ArrowEnd::HollowTriangle,
        RelationEnd::Composition => ArrowEnd::FilledDiamond,
        RelationEnd::Aggregation => ArrowEnd::HollowDiamond,
        RelationEnd::Dependency => ArrowEnd::Open,
        RelationEnd::Lollipop => ArrowEnd::Circle,
    }
}

fn end_label(end: RelationEnd, name: &NodeName, cardinality: Option<&str>) -> Option<String> {
    if end == RelationEnd::Lollipop {
        Some(cardinality.map_or_else(|| name.0.clone(), |value| format!("{name} {value}")))
    } else {
        cardinality.map(str::to_owned)
    }
}

pub(super) fn relation_panel(r: &Relation) -> Panel {
    Panel {
        start: end_mark(r.from_end),
        end: end_mark(r.to_end),
        line: match r.line {
            RelationLine::Solid => LineStyle::Solid,
            RelationLine::Dotted => LineStyle::Dashed,
        },
        m1: end_label(r.from_end, &r.from, r.from_cardinality.as_deref()),
        m2: end_label(r.to_end, &r.to, r.to_cardinality.as_deref()),
        lines: r
            .label
            .iter()
            .flat_map(|s| s.split('\n'))
            .map(Line::plain)
            .collect(),
        ..Panel::for_kind(ElementKind::Relation)
    }
}

#[cfg(test)]
mod annotation_tests {
    use super::is_annotation_line;

    #[test]
    fn in_body_annotation_is_not_a_member() {
        let annotations = vec!["interface".to_owned()];
        assert!(is_annotation_line("<<interface>>", &annotations));
        assert!(is_annotation_line("  << interface >>  ", &annotations));
        assert!(!is_annotation_line("<<service>>", &annotations));
        assert!(!is_annotation_line("+search() void", &annotations));
    }
}
