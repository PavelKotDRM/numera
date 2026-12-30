use numera::*;
use serde_json::Value;

#[test]
fn documented_queries_and_results() {
    let contract = include_str!("../Docs/api-v1.md").replace("\r\n", "\n");
    let mut previous = Value::Null;
    let mut pairs = 0;
    for block in contract.split("```json\n").skip(1) {
        let snippet = block.split("```").next().unwrap();
        let data = serde_json::from_str::<Value>(snippet).unwrap();
        if data.get("status").is_some() {
            assert_eq!(previous, data);
            pairs += 1;
        } else {
            let response = convert_json(snippet.as_bytes());
            assert!(matches!(response, Response::Outcome(_)), "{snippet}");
            previous = serde_json::to_value(response).unwrap();
        }
    }
    assert_eq!(pairs, 2);
}

#[test]
fn batch_examples() {
    let expected = [
        "-0012.50",
        "2",
        "4",
        "21",
        "1.12",
        "2.05 CNY",
        "2 km",
        "sqrt(x^2+1)",
        "5/6",
        "((x)/(2))",
        "sqrt(x^2+1)",
        "3/4",
    ];
    let lines = include_str!("../examples/queries.jsonl").lines();
    assert_eq!(lines.clone().count(), expected.len());
    for (line, value) in lines.zip(expected) {
        let Response::Outcome(Outcome::Complete(data)) = convert_json(line.as_bytes()) else {
            panic!("{line}")
        };
        assert_eq!(data.value, value);
    }
}
