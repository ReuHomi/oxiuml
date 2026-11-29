use oxiuml_syntax::{Block, LineType, NodeName, Participant, ParticipantKind};

use crate::{
    ElementKind,
    measure::{FontSpec, TextMeasure},
    panel::{
        ArrowEnd, GroupName, Line, LineStyle, Panel, UmletDialect, sequence_text::metric_line,
    },
};

pub(super) fn sequence_panel(kind: ElementKind) -> Panel {
    Panel {
        umlet_dialect: UmletDialect::Sequence,
        ..Panel::for_kind(kind)
    }
}

pub(super) fn group(name: &NodeName) -> Option<GroupName> {
    (!name
        .as_str()
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '\u{1c}'..='\u{1f}')))
    .then(|| GroupName::new(format!("seq-{name}")))
    .flatten()
}

pub(super) fn lines(s: &str) -> impl Iterator<Item = &str> {
    s.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
}

pub(super) fn participant_panel(p: &Participant) -> Panel {
    let mut panel = sequence_panel(ElementKind::Generic);
    if p.kind == ParticipantKind::Actor {
        panel.umlet_dialect = UmletDialect::Actor;
        panel.lines.push(Line::plain("«actor»"));
    }
    let label = if p.label.is_empty() {
        p.name.as_str()
    } else {
        &p.label
    };
    panel.lines.extend(lines(label).map(Line::plain));
    panel.group = group(&p.name);
    panel
}

pub(super) fn header_width(panel: &Panel, font: FontSpec, measure: &impl TextMeasure) -> f64 {
    panel
        .lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| {
            let Line::Text { text, .. } = line else {
                return None;
            };
            Some(if i == 0 && panel.umlet_dialect == UmletDialect::Actor {
                measure.layout_stereotype_advance("actor", font)
            } else {
                measure.layout_advance(&metric_line(text), font)
            })
        })
        .fold(0.0, f64::max)
}

pub(super) fn message_panel(line: LineType, label: &str) -> Panel {
    let mut panel = sequence_panel(ElementKind::Relation);
    panel.line = match line {
        LineType::Dotted
        | LineType::DottedOpen
        | LineType::DottedCross
        | LineType::DottedPoint
        | LineType::BidirectionalDotted => LineStyle::Dashed,
        LineType::Solid
        | LineType::SolidOpen
        | LineType::SolidCross
        | LineType::SolidPoint
        | LineType::BidirectionalSolid
        | LineType::Other(_) => LineStyle::Solid,
    };
    if matches!(
        line,
        LineType::BidirectionalSolid | LineType::BidirectionalDotted
    ) {
        panel.start = ArrowEnd::FilledTriangle;
    }
    panel.end = match line {
        LineType::Solid
        | LineType::Dotted
        | LineType::BidirectionalSolid
        | LineType::BidirectionalDotted => ArrowEnd::FilledTriangle,
        LineType::SolidCross | LineType::DottedCross => ArrowEnd::Cross,
        LineType::SolidPoint | LineType::DottedPoint => ArrowEnd::Open,
        LineType::SolidOpen | LineType::DottedOpen | LineType::Other(_) => ArrowEnd::None,
    };
    if !label.is_empty() {
        panel.lines.extend(lines(label).map(Line::plain));
    }
    panel
}

pub(super) fn block_name(block: Block) -> &'static str {
    match block {
        Block::Loop => "loop",
        Block::Alt => "alt",
        Block::Opt => "opt",
        Block::Par | Block::ParOver => "par",
        Block::Critical => "critical",
        Block::Break => "break",
        Block::Rect => "rect",
    }
}

pub(super) fn block_label(prefix: &str, text: &str) -> String {
    if text.is_empty() {
        prefix.into()
    } else if prefix.is_empty() {
        format!("[{text}]")
    } else {
        format!("{prefix} [{text}]")
    }
}
