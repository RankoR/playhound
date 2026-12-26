use super::*;

#[test]
fn extracts_script_json_without_evaluating_javascript() {
    let html = r#"<script>AF_initDataCallback({key: 'ds:5', hash: 'x', data:[1,{"ok":true}], sideChannel: {}});</script>"#;
    let data = parse_html_data(html);
    assert_eq!(data["ds:5"][1]["ok"], true);
}

#[test]
fn parses_clean_and_chunked_rpc_envelopes() {
    let clean = r#"[["wrb.fr","RPC","[1,2]",null]]"#;
    assert_eq!(
        parse_rpc_response(clean, "RPC", "test").unwrap(),
        serde_json::json!([1, 2])
    );
    let chunked = format!(")]}}'\n12\n{clean}\n");
    assert_eq!(
        parse_rpc_response(&chunked, "RPC", "test").unwrap(),
        serde_json::json!([1, 2])
    );
}

#[test]
fn malformed_input_is_an_error_not_a_panic() {
    assert!(parse_rpc_response("not json", "RPC", "test").is_err());
    assert!(parse_html_data("<html><script>broken</script></html>").is_empty());
}

proptest::proptest! {
    #[test]
    fn arbitrary_text_never_panics_html_or_rpc_parsers(input in ".{0,2048}") {
        let _ = parse_html_data(&input);
        let _ = html_to_plain_text(&input);
        let _ = parse_rpc_response(&input, "RPC", "test");
    }

    #[test]
    fn arbitrary_tags_never_panic_html_parsers(input in "(</?(b|br|p|pre|script|style|title|svg|table|template|plaintext)/?>?|<!--|-->|&(amp|lt;|#39)|[<>&\"' \n\\x00a]){0,64}") {
        let _ = parse_html_data(&input);
        let _ = html_to_plain_text(&input);
    }
}

#[test]
fn scripts_are_raw_text() {
    let data = |html: &str| parse_html_data(html).remove("ds:1");
    let script = |value: &str| {
        format!("<script nonce=x>AF_initDataCallback({{key: 'ds:1', data:{value}}});</script>")
    };
    let text = "<b>&amp;</b> </p> <!-- a < b";
    let quoted = serde_json::json!(text).to_string();
    assert_eq!(data(&script(&quoted)), Some(text.into()));
    let unclosed = script("1").replace("</script>", "");
    assert_eq!(data(&unclosed), Some(1.into()));
    assert_eq!(data(&(script("1") + &script("2"))), Some(2.into()));
    // An empty element of a drawing does not hide the scripts behind it.
    for drawing in ["<svg><title/><style/><script/></svg>", "<svg/><path/>"] {
        assert_eq!(data(&(drawing.to_owned() + &script("1"))), Some(1.into()));
    }
    assert_eq!(html_to_plain_text("<svg><script/></svg>&amp;"), "&");
}

#[test]
fn text_that_only_looks_like_a_script_is_ignored() {
    let script = "<script>AF_initDataCallback({key: 'ds:1', data:1});</script>";
    for (start, end) in [
        ("<!--", "-->"),
        ("<textarea>", "</textarea>"),
        ("<title>", "</title>"),
        ("<style>", "</style>"),
        ("<noscript>", "</noscript>"),
        ("<a title=\"", "\">"),
    ] {
        let html = format!("{start}{script}{end}");
        assert!(parse_html_data(&html).is_empty(), "{html}");
    }
}

#[test]
fn scalar_extractors_handle_localized_and_invalid_values() {
    let value = serde_json::json!([["1,234+", "4,7", 1, -1, "https://example.invalid"]]);
    assert_eq!(unsigned(&value, &[0, 0]), Some(1234));
    assert_eq!(float(&value, &[0, 1]), Some(4.7));
    assert_eq!(boolean(&value, &[0, 2]), Some(true));
    assert_eq!(unsigned(&value, &[0, 3]), None);
    assert_eq!(
        url(&value, &[0, 4]).unwrap().host_str(),
        Some("example.invalid")
    );
    assert_eq!(text(&value, &[99]), None);
}

#[test]
fn fields_lists_set_fields_of_plain_and_folded_messages() {
    let numbers = |message: serde_json::Value| {
        let numbers: Vec<_> = fields(&message).iter().map(|(number, _)| *number).collect();
        numbers
    };
    assert_eq!(numbers(serde_json::json!([null, "a", null, "b"])), [2, 4]);
    let folded = serde_json::json!(["a", null, {"7": "b", "5": null, "x": 1}]);
    assert_eq!(numbers(folded), [1, 7]);
    assert_eq!(numbers(serde_json::json!("text")).len(), 0);
    assert_eq!(items(&serde_json::json!([[1, 2]]), &[0]).len(), 2);
    assert_eq!(items(&serde_json::json!([]), &[0]).len(), 0);
}

#[test]
fn html_to_plain_text_decodes_entities_and_preserves_breaks() {
    assert_eq!(
        html_to_plain_text(
            "One<br>Two<br/>Three<BR><b>Bold</b> &amp; &#39;quoted&#39; &quot;hi&quot; &lt;tag&gt;"
        ),
        "One\r\nTwo\r\nThree\r\nBold & 'quoted' \"hi\" <tag>"
    );
    assert_eq!(html_to_plain_text("Plain text"), "Plain text");
}

#[test]
fn html_to_plain_text_reads_broken_html_like_a_browser() {
    for (html, text) in [
        ("", ""),
        ("<p>One <b>two <i>three</b> four", "One two three four"),
        ("</b>One</p></unknown>", "One"),
        ("<ul><li>One<li>Two</ul>", "OneTwo"),
        ("One<!-- <b>no</b> -->Two<!-->Three<!-- end", "OneTwoThree"),
        (
            "&amp &ampx &lt3 &#39 &#x27; &copy2026",
            "& &x <3 ' ' \u{a9}2026",
        ),
        ("&bogus; &; & &amp;lt; &nbsp;|", "&bogus; &; & &lt; \u{a0}|"),
        ("1 < 2, I <3 you, a<", "1 < 2, I <3 you, a<"),
        ("One <b", "One "),
        ("<a href=\"x>y\" title='<br>'>Link</a>", "Link"),
        ("One</br>Two<br class=x>", "One\r\nTwo\r\n"),
        ("One\r\nTwo\rThree\0", "One\nTwo\nThree"),
        ("<pre>\nOne\n</pre>", "One\n"),
        (
            "<script>a &amp; <br></script><style>b</style>",
            "a &amp; <br>b",
        ),
        ("<svg><![CDATA[<b>]]></svg><![CDATA[no]]>", "<b>"),
    ] {
        assert_eq!(html_to_plain_text(html), text, "{html}");
    }
}

#[test]
fn field_lookup_accepts_fields_folded_into_a_trailing_object() {
    let message = serde_json::json!([["title"], null, {"2": ["second"], "146": [["updated"]]}]);
    assert_eq!(text(&message, &[0, 0]).as_deref(), Some("title"));
    assert_eq!(text(&message, &[1, 0]).as_deref(), Some("second"));
    assert_eq!(text(&message, &[145, 0, 0]).as_deref(), Some("updated"));
    // The object itself is not a field, even though it occupies index 2.
    assert_eq!(at(&message, &[2]), None);
    assert_eq!(at(&message, &[99]), None);

    let nested = serde_json::json!([[{"3": [{"1": "deep"}]}]]);
    assert_eq!(text(&nested, &[0, 2, 0]).as_deref(), Some("deep"));
}

#[test]
fn field_lookup_prefers_positional_values_and_keeps_explicit_nulls() {
    let message = serde_json::json!(["positional", null, {"1": "folded"}]);
    assert_eq!(text(&message, &[0]).as_deref(), Some("positional"));
    assert_eq!(at(&message, &[1]), Some(&Value::Null));
    assert_eq!(at(&serde_json::json!([]), &[0]), None);
    assert_eq!(at(&serde_json::json!({"1": "root"}), &[0]), None);
}

#[test]
fn rejected_rpc_rows_keep_their_status_code() {
    let rejected = r#"[["wrb.fr","RPC",null,null,null,[5],"generic"],["di",12]]"#;
    let chunked = format!(")]}}'\n\n58\n{rejected}\n");
    for input in [rejected, chunked.as_str()] {
        let error = parse_rpc_response(input, "RPC", "test").unwrap_err();
        assert!(matches!(
            error,
            Error::RpcStatus {
                operation: "test",
                code: 5
            }
        ));
        assert_eq!(error.kind(), crate::ErrorKind::RpcStatus);
        assert_eq!(
            error.to_string(),
            "test request rejected with RPC status 5 (not found)"
        );
    }
}

#[test]
fn rpc_rows_without_body_or_status_are_unexpected() {
    for input in [
        r#"[["wrb.fr","RPC",null,null,null,null,"generic"]]"#,
        r#"[["wrb.fr","RPC",null]]"#,
        r#"[["wrb.fr","OTHER","[1]",null]]"#,
    ] {
        let error = parse_rpc_response(input, "RPC", "test").unwrap_err();
        assert_eq!(error.kind(), crate::ErrorKind::UnexpectedResponse);
    }
}

#[test]
fn rpc_answer_is_found_among_rows_of_other_calls() {
    let input = r#"[["wrb.fr","OTHER","[1]",null],["wrb.fr","RPC","[2]",null]]"#;
    assert_eq!(
        parse_rpc_response(input, "RPC", "test").unwrap(),
        serde_json::json!([2])
    );
}
