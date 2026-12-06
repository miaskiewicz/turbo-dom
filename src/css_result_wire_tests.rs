use super::*;

fn row(id: u32, decoration: bool) -> ResultRow {
    let units = vec![0, 34, 92, 127, 128, 255, 0xd800, 0xdc00, 0xdfff, 0xffff];
    let values = [
        ("z-index".into(), vec![45, 49]),
        ("color".into(), units.clone()),
        ("--\0\"\\🌕".into(), units.clone()),
    ]
    .into_iter()
    .collect::<BTreeMap<_, _>>();
    let floats = [
        0.0,
        -0.0,
        1.0 / 3.0,
        f64::MIN_POSITIVE,
        f64::MAX,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
    ];
    ResultRow {
        id,
        values: values.clone(),
        renderer_values: values,
        public_keys: vec!["z-index".into(), "color".into(), "--custom".into()],
        declared_text_decoration: decoration.then_some(DeclaredDecoration {
            value: units.clone(),
            origin: "author",
            important: id.is_multiple_of(2),
            inline: id.is_multiple_of(3),
            order: (usize::MAX, id as usize),
        }),
        custom: [("--z".into(), units), ("--a".into(), Vec::new())]
            .into_iter()
            .collect(),
        font_size_px: floats[id as usize % floats.len()],
        root_font_size_px: floats[(id as usize + 1) % floats.len()],
    }
}

#[test]
fn direct_result_bytes_match_the_complete_legacy_value_serializer() {
    for geometry_only in [false, true] {
        for count in [0, 1, 8, 17] {
            for decoration in [false, true] {
                let rows = (0..count).map(|id| row(id, decoration)).collect::<Vec<_>>();
                let expected = serde_json::to_string(&serde_json::json!({
                    "abiVersion": 1, "geometryOnly": geometry_only, "targets": &rows,
                }))
                .unwrap();
                assert_eq!(encode_rows(geometry_only, rows).unwrap(), expected);
            }
        }
    }
}
