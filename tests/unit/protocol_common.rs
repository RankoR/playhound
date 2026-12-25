use super::*;

#[test]
fn query_param_extracts_and_decodes_absolute_and_relative_urls() {
    assert_eq!(
        query_param(
            "https://play.google.com/store/apps/dev?id=EXAMPLE_DEV",
            "id"
        )
        .as_deref(),
        Some("EXAMPLE_DEV")
    );
    assert_eq!(
        query_param(
            "/store/apps/developer?id=Example+Studio%20Inc.&hl=en#top",
            "id"
        )
        .as_deref(),
        Some("Example Studio Inc.")
    );
    assert_eq!(
        query_param("/store/apps/developer?hl=en#id=IGNORED", "id"),
        None
    );
    assert_eq!(query_param("/store/apps/developer?id=&hl=en", "id"), None);
}

#[test]
fn developer_id_handles_urls_plain_values_and_empty_inputs() {
    assert_eq!(
        developer_id(Some(
            "https://play.google.com/store/apps/dev?id=EXAMPLE_DEV".into()
        ))
        .as_deref(),
        Some("EXAMPLE_DEV")
    );
    assert_eq!(
        developer_id(Some(
            "/store/apps/developer?id=Example+Studio%20Inc.&hl=en".into()
        ))
        .as_deref(),
        Some("Example Studio Inc.")
    );
    assert_eq!(
        developer_id(Some("/store/apps/developer?hl=en".into())),
        None
    );
    assert_eq!(
        developer_id(Some("EXAMPLE_DEV".into())).as_deref(),
        Some("EXAMPLE_DEV")
    );
    assert_eq!(developer_id(Some("   ".into())), None);
    assert_eq!(developer_id(None), None);
}
