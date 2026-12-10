use super::*;
use oxiuml_diagram::{LayoutWarning, Skipped};
use oxiuml_sync::Side;

fn routed(a: [i32; 4], b: [i32; 4], edges: &str) -> Layout {
    let [ax, ay, aw, ah] = a;
    let [bx, by, bw, bh] = b;
    with_directives(&format!(
        "classDiagram\nclass A\nclass B\n{edges}\n%% @layout A {ax} {ay}\n%% @layout B {bx} {by}\n%% @size A {aw} {ah}\n%% @size B {bw} {bh}"
    ))
}

#[test]
fn straight_and_parallel_geometry() {
    // RelationRouterTest.straightEndpointsSitOnBorders, coincidentBoxesStillEndOnBorders,
    // separateBoxesKeepTheirEndpointsExactly, coincidentOppositeRelationsDoNotOverlap,
    // verticalNeighboursMeetAtMiddles, parallelLinesAreSpreadAndStayOnBorders,
    // reversedLineOfSamePairDoesNotCollide, spreadIsClampedInsideSmallBoxes.
    let l = routed([20, 20, 100, 60], [200, 160, 80, 30], "A -- B");
    let p = points(relations(&l).next().unwrap());
    assert!(border(rect(&l, "A"), p[0]) < 1. && border(rect(&l, "B"), p[1]) < 1.);
    let a = [100, 100, 80, 30];
    let l = routed(a, a, "A -- B");
    assert_eq!(
        points(relations(&l).next().unwrap()),
        [RelPoint::new(180., 115.), RelPoint::new(100., 115.)]
    );
    let l = routed(a, a, "A -- B\nB -- A");
    let p: Vec<_> = relations(&l).map(points).collect();
    assert_ne!(p[0][0], p[1][1]);
    assert!(p.iter().flatten().all(|&p| border(rect(&l, "A"), p) < 1.));
    let l = routed([0, 0, 80, 30], [-115, 50, 80, 30], "A -- B");
    assert_eq!(
        points(relations(&l).next().unwrap()),
        [RelPoint::new(6., 30.), RelPoint::new(-40., 50.)]
    );
    let a = [20, 20, 80, 40];
    let b = [20, 140, 80, 40];
    let l = routed(a, b, "A -- B");
    assert_eq!(
        points(relations(&l).next().unwrap()),
        [RelPoint::new(60., 60.), RelPoint::new(60., 140.)]
    );
    for edges in ["A -- B\nA -- B", "A -- B\nB -- A"] {
        let l = routed(a, b, edges);
        let mut p: Vec<_> = relations(&l)
            .flat_map(points)
            .filter(|p| p.y < 100.)
            .collect();
        p.sort_by(|a, b| a.x.total_cmp(&b.x));
        assert_eq!(p, [RelPoint::new(50., 60.), RelPoint::new(70., 60.)]);
    }
    let l = routed([20, 20, 80, 30], [200, 20, 80, 30], &"A -- B\n".repeat(5));
    for e in relations(&l) {
        let p = points(e);
        assert!(border(rect(&l, "A"), p[0]) < 1. && border(rect(&l, "B"), p[1]) < 1.);
    }
}

#[test]
fn ox05_extreme_class_positions_skip_the_relation_with_a_warning() {
    let source =
        "classDiagram\nA --> B\n%% @layout A -2000000000 20\n%% @layout B 2000000000 20\n";
    let diagram = model(source);
    let class = class_model(&diagram);
    let relation = &class.relations[0];
    let key = Key::Relation(relation_ids(&class.relations)[&relation.index].clone());
    let layout = with_directives(source);
    assert_eq!(rect(&layout, "A").origin, Point::new(-2_000_000_000, 20));
    assert_eq!(rect(&layout, "B").origin, Point::new(2_000_000_000, 20));
    assert!(relations(&layout).next().is_none());
    assert_eq!(
        layout.skipped,
        [Skipped::Relation {
            index: relation.index,
            span: relation.range,
        }]
    );
    assert_eq!(layout.warnings, [LayoutWarning::GeometryOutOfRange(key)]);
}

#[test]
fn ox05_normalized_margin_cannot_overflow_the_document_edge() {
    let layout = with_directives(concat!(
        "classDiagram\nA -- B\n",
        "%% @route A B none none solid 0 right:10 2147483630,20 left:10\n",
    ));
    assert!(relations(&layout).next().is_none());
    assert!(matches!(
        layout.warnings.as_slice(),
        [LayoutWarning::GeometryOutOfRange(Key::Relation(_))]
    ));
}

#[test]
fn class_loops_lollipops_and_routes() {
    // RelationRouterTest.selfLoopStartsAndEndsOnBorder, lollipopRunsRightFromBox,
    // geometryIsRelativeAndGridAligned. RelationRouteTest.aDistanceLongerThanAShrunkSideStopsAtItsEnd,
    // endpointsFollowTheBoxesButBendsStay, theConverterDrawsTheRouteAndKeepsOtherLinesAsBefore.
    let l = routed(
        [20, 20, 100, 60],
        [200, 160, 80, 30],
        "A -- A\nA -- A\nIface ()-- A\nA --() Other",
    );
    let p: Vec<_> = relations(&l).map(points).collect();
    assert_eq!(
        p[0],
        [
            (100., 20.),
            (100., -10.),
            (150., -10.),
            (150., 40.),
            (120., 40.)
        ]
        .map(|(x, y)| RelPoint::new(x, y))
    );
    assert!(p[1][1].y < p[0][1].y);
    for &p in &p[0][1..4] {
        assert!(border(rect(&l, "A"), p) >= 20.);
    }
    assert_eq!(p[2], [RelPoint::new(160., 40.), RelPoint::new(120., 40.)]);
    assert_eq!(p[3], [RelPoint::new(120., 70.), RelPoint::new(160., 70.)]);
    let source = "classDiagram\nA -- B\nA -- B\n%% @layout A 13 17\n%% @layout B 141 155\n%% @route A B none none solid 0 top:50 bottom:0";
    let l = with_directives(source);
    let e = relations(&l).next().unwrap();
    // Force the original geometry oracle points independently of any arrow sizing.
    let source = source
        .replace("bottom:0", "top:0")
        .replace("13 17", "13 47");
    let l2 = with_directives(&source);
    let e2 = relations(&l2).next().unwrap();
    assert_eq!(e2.bounds, Rect::new(50, 30, 110, 140));
    assert_eq!(
        e2.points,
        [RelPoint::new(13., 17.), RelPoint::new(91., 125.)]
    );
    assert_eq!(
        points(e),
        [RelPoint::new(63., 17.), RelPoint::new(141., 185.)]
    );
    let plain =
        with_directives("classDiagram\nA -- B\nA -- B\n%% @layout A 13 17\n%% @layout B 141 155");
    assert_eq!(relations(&l).nth(1), relations(&plain).nth(1));
    for (pos, from, to) in [
        (20, RelPoint::new(100., 50.), RelPoint::new(141., 155.)),
        (83, RelPoint::new(163., 50.), RelPoint::new(141., 155.)),
    ] {
        let l = with_directives(&format!(
            "classDiagram\nA -- B\n%% @layout A {pos} 20\n%% @layout B 141 155\n%% @route A B none none solid 0 right:300 200,33 top:0"
        ));
        assert_eq!(
            points(relations(&l).next().unwrap()),
            [from, RelPoint::new(200., 33.), to]
        );
    }
}

#[test]
fn valid_route_anchor_types_and_negative_distances() {
    // RelationRouteTest.pointsOnEachSideGetThatSideAndTheDistanceFromItsStart,
    // equalityAndSameBends, negativeDistancesAreRejected. Inverse hit-testing is P5.
    let route = |first| {
        let parsed = parse(&format!(
            "classDiagram\nA -- B\n%% @route A B none none solid 0 {first} 30,40 bottom:10"
        ));
        oxiuml_sync::read(&parsed).route.into_values().next()
    };
    for (label, side) in [
        ("top:23", Side::Top),
        ("right:23", Side::Right),
        ("bottom:23", Side::Bottom),
        ("left:23", Side::Left),
    ] {
        let value = route(label).unwrap();
        assert_eq!(value.from.side, side);
        assert_eq!(value.from.offset, 23);
        assert_eq!(value, route(label).unwrap());
        assert_eq!(value.bends, route("left:17").unwrap().bends);
    }
    assert!(route("top:-1").is_none());
}

// P5: RelationRouteTest.aDetachedEndpointSnapsToTheNearestSide and the nearest-edge
// portion of pointsOnEachSideGetThatSideAndTheDistanceFromItsStart are inverse
// routing tests (canvas geometry -> source directive), not converter behavior.
