use super::{
    Change, ColorChange, CommitResult, DirectiveSize, Directives, EditAspect, StatementTarget,
    StyleChange, Target, style_target,
};
use crate::{Element, apply::CanvasEdit, panel::Color};

pub(super) fn append(
    element: &Element,
    directives: &Directives,
    edits: &[CanvasEdit],
    output: &mut CommitResult,
) {
    let Some(target) = style_target(&element.key) else {
        return;
    };
    let mut colors = StyleChange::default();
    for edit in edits {
        let change = match edit.aspect {
            EditAspect::Size => {
                let (Target::Class(name) | Target::Participant(name)) = &target else {
                    continue;
                };
                let Ok(width) = u32::try_from(element.bounds.size.width) else {
                    continue;
                };
                let Ok(height) = u32::try_from(element.bounds.size.height) else {
                    continue;
                };
                if width == 0 || height == 0 {
                    continue;
                }
                Some(Change::Resized(
                    name.clone(),
                    DirectiveSize { width, height },
                ))
            }
            EditAspect::Font
                if matches!(
                    target,
                    Target::Class(_) | Target::Participant(_) | Target::Relation(_)
                ) =>
            {
                let size = element.panel.font_size.unwrap_or_default().get();
                if size < 1.0 || size.fract() != 0.0 {
                    continue;
                }
                #[allow(clippy::cast_possible_truncation)]
                // The validated type bounds this integral value to 5000.
                Some(Change::FontChanged(
                    target.clone(),
                    oxiuml_sync::FontSize(size as i32),
                ))
            }
            EditAspect::Fill | EditAspect::Stroke => {
                let fill = edit.aspect == EditAspect::Fill;
                if fill
                    && matches!(
                        target,
                        Target::Statement(
                            StatementTarget::Message(_) | StatementTarget::Divider(_)
                        )
                    )
                {
                    continue;
                }
                let (value, known) = if fill {
                    (
                        element.panel.bg,
                        directives
                            .style
                            .get(&target)
                            .and_then(|style| style.fill.as_ref()),
                    )
                } else {
                    (
                        element.panel.fg,
                        directives
                            .style
                            .get(&target)
                            .and_then(|style| style.stroke.as_ref()),
                    )
                };
                let patch = if let Some(value) = value {
                    let Some(color) = source_color(value) else {
                        continue;
                    };
                    ColorChange::Set(color)
                } else {
                    // Resetting an implicit converter color cannot be expressed by removing a directive.
                    if known.is_none() && !matches!(target, Target::Class(_) | Target::Relation(_))
                    {
                        continue;
                    }
                    ColorChange::Reset
                };
                if fill {
                    colors.fill = patch;
                } else {
                    colors.stroke = patch;
                }
                None
            }
            _ => continue,
        };
        output.changes.extend(change);
        output.accepted.push(edit.clone());
    }
    if colors != StyleChange::default() {
        output.changes.push(Change::Restyled(target, colors));
    }
}

fn source_color(color: Color) -> Option<oxiuml_sync::Color> {
    match color {
        Color::Rgb { r, g, b } => oxiuml_sync::Color::parse(&format!("#{r:02x}{g:02x}{b:02x}")),
        Color::Named(color) => oxiuml_sync::Color::parse(color.name()),
        Color::Transparent => oxiuml_sync::Color::parse("transparent"),
    }
}
