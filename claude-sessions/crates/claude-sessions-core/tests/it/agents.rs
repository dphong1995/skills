use claude_sessions_core::agents::parse;

const SAMPLE: &str = r#"[{"pid":87451,"id":"b8aa8b4a","cwd":"/Users/phong/talo6-dct-frontend","kind":"background","startedAt":1797561974479,"sessionId":"b8aa8b4a-c9f7-4935-82d2-bcc859f50522","name":"role_home","status":"busy","state":"working"},{"pid":7603,"cwd":"/Users/phong/.claude/skills-repo","kind":"interactive","startedAt":1797563484998,"sessionId":"65d2e58b-37fa-4a9c-af2d-499331ece2e8","name":"skills-repo-12","status":"busy"},{"pid":6901,"id":"45cdf19f","cwd":"/Users/phong/.claude/skills-repo","kind":"background","startedAt":1797564900000,"sessionId":"45cdf19f-0000-4000-8000-000000000000","name":"ok reply test","status":"idle"}]"#;

#[test]
fn agents_json_contract() {
    let list = parse(SAMPLE.as_bytes()).unwrap();
    let got: Vec<(&str, &str, i32)> = list
        .iter()
        .map(|a| (a.session_id.as_str(), a.kind.as_str(), a.pid))
        .collect();
    assert_eq!(
        got,
        [
            ("b8aa8b4a-c9f7-4935-82d2-bcc859f50522", "background", 87451),
            ("65d2e58b-37fa-4a9c-af2d-499331ece2e8", "interactive", 7603),
            ("45cdf19f-0000-4000-8000-000000000000", "background", 6901),
        ]
    );
    assert!(parse(b"not json").is_none());
    assert!(parse(b"{}").is_none());
    // A renamed field is not a usable list, and neither is a list with one such entry.
    assert!(parse(br#"[{"session_id":"x"}]"#).is_none());
    assert!(parse(br#"[{"sessionId":"x"},{"pid":1}]"#).is_none());
    assert_eq!(parse(b"[]"), Some(vec![]));
}
