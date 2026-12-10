use std::collections::BTreeMap;

use oxiuml_sync::{Directives, Target};
use oxiuml_syntax::ClassDiagram;

use crate::{
    ElementKey, ElementKind, Layout,
    measure::{FontSpec, TextMeasure},
};

use super::common::{capped, ceil, element, font, style};

mod place;
mod rank;
pub(super) mod route;
mod size;
mod text;

pub(super) fn convert(
    model: &ClassDiagram,
    directives: &Directives,
    previous: Option<&Layout>,
    measure: &impl TextMeasure,
    result: &mut Layout,
) {
    let names: Vec<_> = model.classes.iter().map(|c| &c.name).collect();
    let indices: BTreeMap<_, _> = names.iter().enumerate().map(|(i, &n)| (n, i)).collect();
    let mut panels = Vec::with_capacity(names.len());
    let mut sizes = Vec::with_capacity(names.len());
    for class in &model.classes {
        let mut panel = text::class_panel(class);
        let target = Target::Class(class.name.clone());
        let key = ElementKey::Class(class.name.clone());
        panel.font_size = font(directives, &target);
        style(&mut panel, directives, &target);
        sizes.push(size::size(
            &panel,
            directives.size.get(&class.name),
            measure,
            &key,
            result,
        ));
        panels.push(panel);
    }
    let mut counts = vec![0i32; names.len()];
    let mut extra = vec![0; names.len()];
    for r in &model.relations {
        let Some((name, interface, _)) = route::lollipop_box(r) else {
            continue;
        };
        let Some(&i) = indices.get(name) else {
            continue;
        };
        let reach =
            route::LOLLIPOP_FIRST.saturating_add(counts[i].saturating_mul(route::LOLLIPOP_STEP));
        sizes[i].height = sizes[i].height.max(reach.saturating_add(20));
        sizes[i] = capped(sizes[i], &ElementKey::Class(name.clone()), result);
        counts[i] = counts[i].saturating_add(1);
        extra[i] = extra[i].max(ceil(
            f64::from(route::LOLLIPOP_DISTANCE + 10)
                + measure.layout_advance(interface.as_str(), FontSpec::default()),
            10,
        ));
    }
    let mut boxes = place::boxes(model, &names, &sizes, &extra, directives, previous);
    for (name, panel) in names.into_iter().zip(panels) {
        if let Some(bounds) = boxes.get_mut(name) {
            let key = ElementKey::Class(name.clone());
            bounds.size = capped(bounds.size, &key, result);
            result.insert(element(key, ElementKind::Class, *bounds, panel));
        }
    }
    route::convert(&model.relations, &boxes, directives, measure, result);
}
