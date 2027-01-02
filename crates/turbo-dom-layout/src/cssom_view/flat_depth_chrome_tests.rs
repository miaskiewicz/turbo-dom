// Draft helper. Wire only to the reviewed captured fixture after recording.
fn verify_flat_single_depth_case(control: &serde_json::Value) {
    use crate::cssom_view::{hit, metrics};
    use crate::live::{source_id, testing};
    use std::collections::BTreeMap;
    use turbo_dom::rtdom::tree::NodeType;

    assert_eq!(control["browser"], "158.0.8127.88");
    assert_eq!(control["viewport"], serde_json::json!([200, 200]));
    assert_eq!(
        control["collectorSha256"],
        "6692da8a97ed9f62b24b29ef48ffa975c23f92357f99132695b411fa094fb974"
    );
    assert_eq!(
        control["chromeExecutableSha256"],
        "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97"
    );
    let cases = control["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    let case = &cases[2];
    assert_eq!(case["index"], 2);
    let html = case["html"].as_str().unwrap();
    assert_eq!(html, "<!doctype html><body><div style='width:100px;height:80px;transform:rotateZ(0deg)'><div style='position:fixed;width:20px;height:20px;transform:translateZ(100px)'></div></div></body>");
    let (tree, snapshot, styles) = testing::layout(html, "", (200., 200.), Some(1.));
    let root = tree.query_selector("html").unwrap();
    let mut pending = vec![(root, Vec::<usize>::new())];
    let mut paths = BTreeMap::new();
    let mut handles = BTreeMap::new();
    while let Some((node, path)) = pending.pop() {
        if tree.node_type(node) == NodeType::Element {
            paths.insert(source_id(testing::DOCUMENT, node), path.clone());
            handles.insert(path.clone(), node);
        }
        for (index, child) in tree.children(node).into_iter().enumerate() {
            let mut child_path = path.clone();
            child_path.push(index);
            pending.push((child, child_path));
        }
    }
    let children = case["fixedChildren"].as_array().unwrap();
    assert_eq!(children.len(), 1);
    let child = &children[0];
    let path: Vec<usize> = child["path"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_u64().unwrap() as usize)
        .collect();
    let id = source_id(testing::DOCUMENT, handles[&path]);
    let actual = metrics::element_geometry(&snapshot, id).unwrap().bounds;
    let expected_rect = child["rect"].as_array().unwrap();
    assert_eq!(expected_rect.len(), 4);
    assert_eq!(
        [actual.x, actual.y, actual.width, actual.height].map(f64::from),
        std::array::from_fn::<_, 4, _>(|i| expected_rect[i].as_f64().unwrap())
    );
    let points = child["points"].as_array().unwrap();
    let expected_hits = child["hits"].as_array().unwrap();
    assert_eq!(points.len(), 201);
    assert_eq!(expected_hits.len(), 201);
    for index in 0..201 {
        let point = [
            points[index][0].as_f64().unwrap(),
            points[index][1].as_f64().unwrap(),
        ];
        let actual = hit::elements_at_point(&snapshot, &styles, &BTreeMap::new(), point)
            .unwrap()
            .into_iter()
            .map(|id| {
                paths
                    .get(&id)
                    .expect("native element has readonly path")
                    .clone()
            })
            .collect::<Vec<_>>();
        let expected = expected_hits[index]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| {
                entry["path"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_u64().unwrap() as usize)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        assert_eq!(actual, expected, "case2 point {index}: {point:?}");
    }
}

#[test]
fn affine_flat_3d_single_fixed_depth_matches_original_chrome158() {
    use sha2::{Digest, Sha256};
    const RAW: &[u8] = include_bytes!("../../tests/fixtures/flat3d-old-depth-cases-chrome158.json");
    assert_eq!(
        format!("{:x}", Sha256::digest(RAW)),
        "0e97d34444465fafb7b8b36cb4eae0a6f9706164f9041bf4b80b39d653e70854"
    );
    let control = serde_json::from_slice(RAW).unwrap();
    verify_flat_single_depth_case(&control);
}
