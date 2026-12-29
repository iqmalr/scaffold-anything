use serde_json::Value;

const REQUESTS: &str = include_str!("../../../integrations/claude-code/requests.json");

#[test]
fn every_written_request_maps_to_its_expected_combination_or_refusal() {
    let requests: Vec<Value> = serde_json::from_str(REQUESTS).unwrap();
    assert!(requests.len() >= 10);
    let mut accepted = 0;
    let mut refused = 0;
    for case in &requests {
        let request = case["request"].as_str().unwrap();
        let raw = sany_core::parse(&case["config"].to_string())
            .unwrap_or_else(|issues| panic!("{request}: config does not parse: {issues:?}"));
        let outcome = sany_core::resolve(raw);
        let expect = &case["expect"];
        if let Some(id) = expect["combination"].as_str() {
            let config = outcome.unwrap_or_else(|issues| panic!("{request}: {issues:?}"));
            assert_eq!(config.combination, id, "{request}");
            accepted += 1;
        } else {
            let issues = outcome.expect_err(request);
            let (field, code) = (
                expect["refuse"]["field"].as_str().unwrap(),
                expect["refuse"]["code"].as_str().unwrap(),
            );
            assert!(
                issues
                    .iter()
                    .any(|i| i.field == field && i.code.as_str() == code),
                "{request}: wanted {field} {code}, got {issues:?}"
            );
            refused += 1;
        }
    }
    assert!(accepted >= 5 && refused >= 5);
}
