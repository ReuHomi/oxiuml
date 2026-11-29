use super::*;
use oxiuml_diagram::{
    Panel,
    panel::{Color, Line, UmletColor},
};

#[test]
fn example_panels_and_relation_notation() {
    // PanelBuilderExamplesTest.example01ClassWithMembers, example04ExtrasAndColors,
    // example11InlineStyleMatchesMermaid, example02RelationNotation,
    // example10LollipopNameOnCircleEnd, lollipopNameJoinsCardinality, relationTextIsEscaped;
    // ClassDiagramConverterTest.panelTextsComeFromTheBuilders.
    let l = with_directives(BASIC);
    assert_eq!(
        panel(bx(&l, "Animal")),
        "*Animal*\n--\n+String name\n-int age\n--\n+eat(food) void"
    );
    assert_eq!(panel(bx(&l, "Dog")), "*Dog*");
    let l = with_directives(EXTRAS);
    for (n, text) in [
        ("Box", "*Box<T>*"),
        ("Duck", "*오리*"),
        ("Flyer", "<<interface>>\n*Flyer*"),
        ("Dog", "*Dog*\n--\n--\n+bark() void\nbg=#ff99ff"),
    ] {
        assert_eq!(panel(bx(&l, n)), text);
    }
    let l = with_directives(INLINE_STYLE);
    assert_eq!(panel(bx(&l, "Dog")), "*Dog*\nbg=#ddddff\nfg=#333399");
    assert_eq!(
        panel(bx(&l, "Cat")),
        "*Cat*\n--\n+int age\n--\nbg=#ddddff\nfg=#333399"
    );
    assert_eq!(
        relations(&convert(RELATIONS))
            .map(panel)
            .collect::<Vec<_>>(),
        [
            "lt=->\nm1=1\nm2=*\n소유",
            "lt=<<<<<-",
            "lt=<<<<-",
            "lt=.>\n사용",
            "lt=<<.",
            "lt=-"
        ]
    );
    assert_eq!(
        relations(&convert(LOLLIPOP)).map(panel).collect::<Vec<_>>(),
        ["lt=()-\nm1=Drivable", "lt=-()\nm2=Serializable"]
    );
    let mut d = model(LOLLIPOP);
    if let Diagram::Class(m) = &mut d {
        m.relations[1].from_cardinality = Some("1".into());
        m.relations[1].to_cardinality = Some("0..1".into());
    }
    assert_eq!(
        panel(
            relations(&layout(&d, &Directives::default(), None, &ClassMeasure))
                .nth(1)
                .unwrap()
        ),
        "lt=-()\nm1=1\nm2=Serializable 0..1"
    );
    let mut d = model("classDiagram\nA -- B");
    if let Diagram::Class(m) = &mut d {
        m.relations[0].label = Some("<<use>>".into());
    }
    let l = layout(&d, &Directives::default(), None, &ClassMeasure);
    assert_eq!(panel(relations(&l).next().unwrap()), "lt=-\n\\<<use\\>>");
}

#[test]
fn class_text_generics_formatting_and_quoting() {
    // PanelTextTest.escapeQuotesSurvivesUmletReplacement, escapeQuotesOnlyAddsBackslashes,
    // convertGenericsHandlesNesting, memberLineAppliesClassifiers, memberLineKeepsPackageVisibility,
    // memberLineRendersAsOriginalAfterUmletReplacement, nameLineIsBoldAndUsesLabel,
    // nameLineFormatsAsBoldInUmlet, annotationLineKeepsGuillemets;
    // ClassTextBridgeTest.packageVisibilitySurvivesFromBridge.
    let source = "classDiagram\nclass X[\"A*B\"] {\n+String name\n+int count$\n+draw() void*\n+of() Box~T~$\n-Map~K,List~int~~ m\n~int count\n~getCount() int\nList~int~ items\n~List~int~ items\n~int total$\n~List~int~ run()*\nList~List~int~~\nMap~K, V~ m\n+get(List~T~ xs) T\nplain\n}\nclass Box~List~int~~\nclass Flyer {\n<<interface>>\n}";
    let l = convert(source);
    let x = bx(&l, "X");
    let raw = panel(x);
    for line in [
        "*A*B*",
        "+String name",
        "_+int count_",
        "/+draw() void/",
        "_+of() Box<T>_",
        "-Map<K,List<int\\>> m",
        "~int count",
        "~getCount() int",
        "List<int> items",
        "~List<int> items",
        "_~int total_",
        "/~List<int> run()/",
        "List<List<int\\>>",
        "Map<K, V> m",
        "+get(List<T> xs) T",
        "plain",
    ] {
        assert!(raw.lines().any(|s| s == line), "{line:?} not in {raw:?}");
    }
    assert!(matches!(&x.panel.lines[0], Line::Text{text,format} if text=="A*B" && format.bold));
    assert!(x.panel.lines.contains(&Line::plain("-Map<K,List<int>> m")));
    let mut generic = model("classDiagram\nclass Box");
    if let Diagram::Class(m) = &mut generic {
        m.classes[0].generic = Some("List~int~".into());
    }
    let generic = layout(&generic, &Directives::default(), None, &ClassMeasure);
    assert_eq!(panel(bx(&generic, "Box")), "*Box<List<int\\>>*");
    assert!(panel(bx(&l, "Flyer")).starts_with("<<interface>>\n"));
    assert_eq!(bx(&l, "Flyer").panel.lines[0], Line::plain("«interface»"));
    for s in [
        "",
        "a",
        "<<",
        ">>",
        "<<<",
        ">>>>",
        "<<interface>>",
        "Map<K,List<int>>",
        "a << b >> c",
        "\\<<",
        "x<y>z",
        "<<<<<",
    ] {
        let p = Panel {
            lines: vec![Line::plain(s)],
            ..Panel::default()
        };
        let serialized = p.to_umlet(Kind::Class);
        assert_eq!(Panel::parse_umlet(Kind::Class, &serialized), p);
        assert_eq!(
            serialized.trim_start_matches("\\!").replace('\\', ""),
            s.replace('\\', "")
        );
    }
    let p = Panel {
        lines: vec![Line::plain("<<<<")],
        ..Panel::default()
    };
    assert_eq!(p.to_umlet(Kind::Class), "\\<<\\<<");
}

#[test]
fn class_style_order_and_normalized_color() {
    // PanelBuilderExamplesTest.trailingSemicolonIsNotPartOfColor, classDefOnlyColorsClassesTaggedBeforeIt,
    // laterStatementWinsBetweenStyleAndClassDef, sameClassDefTwiceAddsUp,
    // inlineStyleNameComesFromStyleNameField, laterStyleWins, unknownClassDefAndOtherPropertiesGiveNoColor;
    // ClassTextBridgeTest.styleTrailingSemicolonFromBridge;
    // ColorTextTest.expandsThreeDigitHex, keepsSixDigitHexAndNames, umletReadsExpandedColorAsIntended,
    // picksFillAndStrokeInOrder; ManualSizeAndFontTest.cssGrayNamesBecomeUmletNames.
    for (styles, suffix) in [
        ("style Dog fill:#111;", "\nbg=#111111"),
        (
            "style Dog fill:#111,stroke:#333 ;",
            "\nbg=#111111\nfg=#333333",
        ),
        (
            "cssClass \"Dog\" warm\nclassDef warm fill:#fdd;",
            "\nbg=#ffdddd",
        ),
        ("classDef warm fill:#fdd\ncssClass \"Dog\" warm", ""),
        (
            "cssClass \"Dog\" warm\nclassDef warm fill:#fdd\nstyle Dog fill:#f9f",
            "\nbg=#ff99ff",
        ),
        (
            "cssClass \"Dog\" warm\nstyle Dog fill:#f9f\nclassDef warm fill:#fdd",
            "\nbg=#ffdddd",
        ),
        (
            "style Dog fill:#f9f\ncssClass \"Dog\" warm\nclassDef warm fill:#fdd",
            "\nbg=#ffdddd",
        ),
        (
            "cssClass \"Dog\" warm\nclassDef warm fill:#fdd\nclassDef warm stroke:#333",
            "\nbg=#ffdddd\nfg=#333333",
        ),
        (
            "cssClass \"Dog\" warm\nclassDef warm fill:#fdd\nclassDef warm fill:#0f0",
            "\nbg=#00ff00",
        ),
        ("class Dog:::warm\nclassDef warm fill:#fdd", "\nbg=#ffdddd"),
        ("style Dog fill:#111\nstyle Dog fill:#222", "\nbg=#222222"),
        ("cssClass \"Dog\" missing\nstyle Dog stroke-width:4px", ""),
        (
            "style Dog stroke:#AbC,fill:#ABCDEF,color:black",
            "\nbg=#abcdef\nfg=#aabbcc",
        ),
        (
            "style Dog fill:darkgray,stroke:LightGrey",
            "\nbg=dark_gray\nfg=light_gray",
        ),
        ("style Dog fill:grey,stroke:red", "\nbg=gray\nfg=red"),
    ] {
        let l = with_directives(&format!("classDiagram\nclass Dog\n{styles}"));
        assert_eq!(panel(bx(&l, "Dog")), format!("*Dog*{suffix}"), "{styles}");
    }
    let l = with_directives("classDiagram\nclass Dog\nstyle Dog stroke:red,fill:#f9f");
    assert_eq!(
        bx(&l, "Dog").panel.bg,
        Some(Color::Rgb {
            r: 255,
            g: 153,
            b: 255
        })
    );
    assert_eq!(bx(&l, "Dog").panel.fg, Some(Color::Named(UmletColor::Red)));
}

#[test]
fn every_class_relation_marker_and_invalid_tokens() {
    // RelationNotationTest.designExamples, everyEndOnBothSides, rejectsUnknownEnd, rejectsUnknownLine.
    for (end, left, right) in [
        (RelationEnd::None, "", ""),
        (RelationEnd::Extension, "<<", ">>"),
        (RelationEnd::Composition, "<<<<<", ">>>>>"),
        (RelationEnd::Aggregation, "<<<<", ">>>>"),
        (RelationEnd::Dependency, "<", ">"),
        (RelationEnd::Lollipop, "()", "()"),
    ] {
        for is_left in [true, false] {
            let mut diagram = model("classDiagram\nA -- B");
            if let Diagram::Class(m) = &mut diagram {
                if is_left {
                    m.relations[0].from_end = end;
                } else {
                    m.relations[0].to_end = end;
                }
            }
            let l = layout(&diagram, &Directives::default(), None, &ClassMeasure);
            let r = relations(&l).next().unwrap();
            assert_eq!(
                panel(r).lines().next().unwrap(),
                if is_left {
                    format!("lt={left}-")
                } else {
                    format!("lt=-{right}")
                }
            );
        }
    }
    for input in ["lt={invalid}-", "lt=~"] {
        assert_eq!(
            Panel::parse_umlet(Kind::Relation, input).lines,
            [Line::plain(input)]
        );
    }
}
