use super::*;

#[test]
fn original_edge_deltas() {
    let p = |(x, y)| RelPoint::new(x, y);
    let e = |(a, b)| [p(a), p(b)];
    let cases = [
        // moveLineLeft40_pointLeft40
        (
            (20., 20.),
            ((20., 10.), (20., 30.)),
            ((-20., 10.), (-20., 30.)),
            (-40, 0),
        ),
        // moveLineRight40_pointRight40
        (
            (20., 20.),
            ((20., 10.), (20., 30.)),
            ((60., 10.), (60., 30.)),
            (40, 0),
        ),
        // moveLineUp40_pointUp40
        (
            (20., 20.),
            ((10., 20.), (30., 20.)),
            ((10., -20.), (30., -20.)),
            (0, -40),
        ),
        // moveLineLeftDown40_pointLeftDown40 (the original inputs translate right)
        (
            (20., 20.),
            ((10., 20.), (30., 20.)),
            ((50., 60.), (70., 60.)),
            (40, 40),
        ),
        // moveLineRightDown10_pointRightDown10
        (
            (20., 20.),
            ((20., 10.), (20., 30.)),
            ((30., 20.), (30., 40.)),
            (10, 10),
        ),
        // resizeLineVertical_pointStaysSame
        (
            (20., 20.),
            ((20., 10.), (20., 80.)),
            ((20., 10.), (20., 20.)),
            (0, 0),
        ),
        // resizeLineVertical_pointMovesToLowerEnd
        (
            (20., 70.),
            ((20., 10.), (20., 80.)),
            ((20., 10.), (20., 30.)),
            (0, -40),
        ),
        // resizeLineHorizontal_pointStaysOnLeftEnd
        // resizeLineHorizontal_pointStaysSame (identical Java inputs and assertion)
        (
            (20., 50.),
            ((20., 50.), (150., 50.)),
            ((100., 50.), (150., 50.)),
            (80, 0),
        ),
        // resizeLineVertical_pointStaysOnUpperEnd
        (
            (20., 50.),
            ((20., 50.), (20., 200.)),
            ((20., 150.), (20., 200.)),
            (0, 100),
        ),
        // moveHorizontalResizeVertical_pointMovesHorizontalAndStaysSameVertical
        (
            (100., 100.),
            ((100., 10.), (100., 200.)),
            ((60., 10.), (60., 150.)),
            (-40, 0),
        ),
        // moveHorizontalResizeVertical_pointMovesHorizontalAndMovesToEndVertical
        (
            (50., 50.),
            ((50., 10.), (50., 200.)),
            ((100., 10.), (100., 30.)),
            (50, -20),
        ),
        // moveVerticalResizeHorizontal_pointMovesVerticalAndStaysSameHorizontal
        (
            (50., 50.),
            ((10., 50.), (200., 50.)),
            ((10., 100.), (50., 100.)),
            (0, 50),
        ),
        // moveVerticalResizeHorizontal_pointMovesVerticalAndStaysOnLeftEnd
        (
            (50., 50.),
            ((10., 50.), (200., 50.)),
            ((10., 100.), (20., 100.)),
            (-30, 50),
        ),
    ];
    for (point, old, new, (dx, dy)) in cases {
        assert_eq!(
            edge_delta(p(point), e(old), e(new)),
            Vector::new(dx, dy),
            "{point:?}, {old:?}, {new:?}"
        );
    }
}
