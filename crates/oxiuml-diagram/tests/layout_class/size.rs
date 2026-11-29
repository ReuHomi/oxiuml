use super::*;

#[test]
fn box_size_content_and_grid() {
    // BoxSizerTest.nameOnlyBoxIsMinimum, membersAddLinesAndSeparators,
    // settingLinesDoNotCount, resultIsMultipleOfTen, manualSideIsCappedWithoutOverflow.
    assert_eq!(
        rect(&convert("classDiagram\nclass Dog"), "Dog").size,
        oxiuml_diagram::geom::Size::new(80, 30)
    );
    let l = convert(BASIC);
    assert_eq!(
        rect(&l, "Animal").size,
        oxiuml_diagram::geom::Size::new(140, 100)
    );
    let colored = with_directives(&format!("{BASIC}\nstyle Animal fill:#f9f,stroke:#333"));
    assert_eq!(rect(&colored, "Animal").size, rect(&l, "Animal").size);
    for width in [300, 301, i32::MAX, 10_000] {
        let l = with_directives(&format!("classDiagram\nclass Dog\n%% @size Dog {width} 30"));
        assert_eq!(
            rect(&l, "Dog").size.width,
            width
                .saturating_add(9)
                .div_euclid(10)
                .saturating_mul(10)
                .min(10_000)
        );
        assert_eq!(!l.warnings.is_empty(), width > 10_000);
    }
    for n in 1..30 {
        let l = convert(&format!(
            "classDiagram\nclass N {{\n{}}}",
            format!("{}\n", "x".repeat(n)).repeat(n)
        ));
        let s = rect(&l, "N").size;
        assert_eq!((s.width % 10, s.height % 10), (0, 0));
    }
}

#[test]
fn manual_box_sizes_fonts_and_cap() {
    // ManualSizeAndFontTest.withoutSizesAndFontsTheResultIsUnchanged, aLargerManualSizeIsUsedAsIs,
    // aManualSizeSmallerThanTheContentGrowsToFit, aHugeFontDoesNotOverflowTheLayout,
    // aHugeManualSizeIsCappedNotLost, manualSizesAreRoundedUpToTheGrid,
    // aManualSizeWinsOverAWiderPreviousBoxSoShrinkingSticks,
    // aFontSizeIsAddedToThePanelAndTheBoxGrowsWithIt, boxSizerIgnoresTheFontSizeLine,
    // scaledMeasurerScalesWidthAndLineHeight.
    for source in [BASIC, RELATIONS, EXTRAS, LOLLIPOP] {
        assert_eq!(
            convert(source),
            layout(&model(source), &Directives::default(), None, &ClassMeasure)
        );
    }
    let natural = rect(&convert(BASIC), "Animal");
    let resized = |w, h| with_directives(&format!("{BASIC}\n%% @size Animal {w} {h}"));
    let l = resized(natural.size.width + 100, natural.size.height + 40);
    assert_eq!(
        rect(&l, "Animal").size,
        oxiuml_diagram::geom::Size::new(natural.size.width + 100, natural.size.height + 40)
    );
    assert_eq!(rect(&resized(10, 10), "Animal").size, natural.size);
    assert_eq!(
        rect(&resized(301, 155), "Animal").size,
        oxiuml_diagram::geom::Size::new(310, 160)
    );
    let l = resized(i32::MAX, 30);
    assert_eq!(rect(&l, "Animal").size.width, 10_000);
    assert_eq!(
        l.warnings,
        [oxiuml_diagram::LayoutWarning::SizeCapped(Key::Class(
            "Animal".into()
        ))]
    );
    let l = with_directives(&format!("{BASIC}\n%% @font Animal {}", i32::MAX));
    let big = rect(&l, "Animal");
    assert!((1..=10_000).contains(&big.size.width) && (1..=10_000).contains(&big.size.height));
    no_overlap(&l);
    assert_eq!(
        l.warnings,
        [oxiuml_diagram::LayoutWarning::SizeCapped(Key::Class(
            "Animal".into()
        ))]
    );
    let old = with_directives(&format!(
        "{BASIC}\n%% @size Animal 400 200\n%% @layout Animal 100 100"
    ));
    for fix in ["", "%% @layout Animal 100 100"] {
        let p = parse(&format!("{BASIC}\n%% @size Animal 250 200\n{fix}"));
        let l = layout(
            p.diagram.as_ref().unwrap(),
            &oxiuml_sync::read(&p),
            Some(&old),
            &ClassMeasure,
        );
        assert_eq!(rect(&l, "Animal").size.width, 250);
    }
    assert_eq!(
        rect(
            &layout(
                &model(BASIC),
                &Directives::default(),
                Some(&old),
                &ClassMeasure
            ),
            "Animal"
        )
        .size
        .width,
        400
    );
    let plain = with_directives(EXTRAS);
    let big = with_directives(&format!("{EXTRAS}\n%% @font Dog 28"));
    assert_eq!(
        panel(bx(&big, "Dog")),
        format!("{}\nfontsize=28", panel(bx(&plain, "Dog")))
    );
    assert!(
        rect(&big, "Dog").size.width > rect(&plain, "Dog").size.width
            && rect(&big, "Dog").size.height > rect(&plain, "Dog").size.height
    );
    let standard = with_directives(&format!("{EXTRAS}\n%% @font Dog 14"));
    assert_eq!(rect(&standard, "Dog"), rect(&plain, "Dog"));
    let f = FontSpec {
        size: oxiuml_diagram::panel::FontSize::new(28.).unwrap(),
        ..FontSpec::default()
    };
    assert!(
        (ClassMeasure.layout_advance("abc", f)
            - 2. * ClassMeasure.layout_advance("abc", FontSpec::default()))
        .abs()
            < f64::EPSILON
    );
    assert!(
        (ClassMeasure.layout_line_height(f)
            - 2. * ClassMeasure.layout_line_height(FontSpec::default()))
        .abs()
            < f64::EPSILON
    );
}
