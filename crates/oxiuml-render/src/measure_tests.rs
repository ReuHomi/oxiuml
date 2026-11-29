use crate::{FontSpec, Fonts, Metrics};

const TABLE: &str = include_str!("../../../docs/design/ref/measure/measure.tsv");

#[test]
fn windows_reference_measurements_match_every_table_row() {
    let fonts = match Fonts::load() {
        Ok(fonts) if fonts.has_windows_reference_fonts() => fonts,
        _ => {
            eprintln!(
                "skipping measure.tsv: Windows Arial and Malgun Gothic fonts are not both available"
            );
            return;
        }
    };
    let metrics = Metrics::new(&fonts);
    let mut checked = 0;
    let mut max_error = 0.0_f64;

    for (line_index, line) in TABLE.lines().enumerate().skip(1) {
        let columns: Vec<_> = line.split('\t').collect();
        assert!(
            columns.len() >= 5,
            "invalid measurement row {}: {line:?}",
            line_index + 1
        );
        let size = columns[1].parse::<f64>().expect("size column");
        let (bold, italic) = match columns[2] {
            "-" | "0" => (false, false),
            "1" => (true, false),
            "2" => (false, true),
            other => panic!("unknown font style {other:?} on row {}", line_index + 1),
        };
        let spec = FontSpec { size, bold, italic };
        let expected_advance = columns[4].parse::<f64>().expect("advance column");
        if columns[0] == "generator" && columns[3] == "(lineHeight)" {
            max_error = max_error.max(check_value(
                metrics.line_height(spec),
                expected_advance,
                line_index + 1,
                "lineHeight",
            ));
        } else if columns[0] == "generator" {
            let (text, styled_spec) = generator_text_style(columns[3], spec);
            max_error = max_error.max(check_value(
                metrics.advance(&text, styled_spec),
                expected_advance,
                line_index + 1,
                "generator advance",
            ));
        } else {
            let text = columns[3];
            max_error = max_error.max(check_value(
                metrics.advance(text, spec),
                expected_advance,
                line_index + 1,
                "advance",
            ));
            for (index, actual, name) in [
                (5, metrics.visible_advance(text, spec), "visible advance"),
                (6, metrics.ascent(spec), "ascent"),
                (7, metrics.descent(spec), "descent"),
                (8, metrics.ink_height(text, spec), "ink height"),
            ] {
                if let Some(expected) = columns.get(index).filter(|field| !field.is_empty()) {
                    max_error = max_error.max(check_value(
                        actual,
                        expected.parse::<f64>().expect("metric column"),
                        line_index + 1,
                        name,
                    ));
                }
            }
        }
        checked += 1;
    }

    eprintln!("measure.tsv: {checked} rows passed; maximum absolute error {max_error:.6} px");
    assert!(checked > 0, "measurement table had no data rows");
    assert!(
        max_error <= 0.01,
        "maximum measurement error {max_error:.6} exceeds 0.01 px"
    );
}

fn generator_text_style(source: &str, mut font: FontSpec) -> (String, FontSpec) {
    let mut text = String::with_capacity(source.len());
    let mut offset = 0;
    while offset < source.len() {
        let remaining = &source[offset..];
        let replacement = if remaining.starts_with("\\<<") {
            Some((3, "<<"))
        } else if remaining.starts_with("\\>>") {
            Some((3, ">>"))
        } else if remaining.starts_with("<<") {
            Some((2, "«"))
        } else if remaining.starts_with(">>") {
            Some((2, "»"))
        } else {
            None
        };
        if let Some((length, replacement)) = replacement {
            text.push_str(replacement);
            offset += length;
        } else if let Some(character) = remaining.chars().next() {
            text.push(character);
            offset += character.len_utf8();
        }
    }

    while let Some(first) = text.chars().next() {
        let Some(last) = text.chars().next_back() else {
            break;
        };
        let first_len = first.len_utf8();
        let last_len = last.len_utf8();
        if first != last || text.len() <= first_len + last_len {
            break;
        }
        match first {
            '*' => font.bold = true,
            '/' => font.italic = true,
            '_' => {}
            _ => break,
        }
        text = text[first_len..text.len() - last_len].to_owned();
    }
    (text, font)
}

fn check_value(actual: f64, expected: f64, row: usize, metric: &str) -> f64 {
    let error = (actual - expected).abs();
    assert!(
        error <= 0.01,
        "measure.tsv row {row} {metric}: expected {expected:.8}, got {actual:.8} (error {error:.8})"
    );
    error
}
