use super::*;

#[test]
fn parses_all_cli_subcommands_without_network() {
    use clap::Parser;
    for args in [
        vec!["playhound", "app", "com.example.app"],
        vec!["playhound", "apps", "com.example.one", "com.example.two"],
        vec!["playhound", "search", "example"],
        vec!["playhound", "list"],
        vec!["playhound", "reviews", "com.example.app"],
        vec!["playhound", "similar", "com.example.app"],
        vec![
            "playhound",
            "similar",
            "--cluster",
            "same-developer",
            "com.example.app",
        ],
        vec!["playhound", "developer", "1000000000000000001"],
        vec![
            "playhound",
            "developer-apps",
            "--limit",
            "100",
            "1000000000000000001",
        ],
        vec!["playhound", "suggest", "example"],
        vec![
            "playhound",
            "check-all",
            "--app-id",
            "com.example.app",
            "--query",
            "example",
        ],
    ] {
        assert!(Cli::try_parse_from(args).is_ok());
    }
}

#[test]
fn cluster_names_are_checked() {
    assert_eq!(parse_cluster("similar"), Ok(AppCluster::Similar));
    assert_eq!(
        parse_cluster("Same-Developer"),
        Ok(AppCluster::SameDeveloper)
    );
    assert!(parse_cluster("other").is_err());
}

#[test]
fn rejected_calls_share_the_exit_status_of_failed_requests() {
    let rejected = Error::RpcStatus {
        operation: "test",
        code: 5,
    };
    let failed = Error::HttpStatus { status: 500 };
    assert_eq!(
        format!("{:?}", exit_code(&rejected)),
        format!("{:?}", exit_code(&failed))
    );
}

#[test]
fn batch_output_reports_every_application_on_its_own() {
    let missing = Err(Error::AppNotFound {
        app_id: "com.example.missing".into(),
    });
    let json = serde_json::to_value(AppLookup::new("com.example.missing", &missing)).unwrap();
    assert_eq!(
        json,
        json!({
            "app_id": "com.example.missing",
            "ok": false,
            "error": "application not found: com.example.missing",
            "kind": "NotFound"
        })
    );
    let app: playhound::AppDetails =
        serde_json::from_str(include_str!("../fixtures/live/app.json")).unwrap();
    let json = serde_json::to_value(AppLookup::new("com.example.app", &Ok(app))).unwrap();
    assert_eq!(json["ok"], true);
    assert_eq!(json["value"]["title"], "Example App");
    assert_eq!(json.get("error"), None);
}

#[test]
fn a_batch_fails_only_for_errors_other_than_missing_applications() {
    let missing = || Error::AppNotFound {
        app_id: "com.example.missing".into(),
    };
    assert!(first_failure(vec![Ok(()), Err(missing())]).is_ok());
    let error = first_failure(vec![
        Err(missing()),
        Err(Error::HttpStatus { status: 403 }),
        Err::<(), _>(Error::RateLimited { retry_after: None }),
    ])
    .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::HttpStatus);
}

#[test]
fn developer_checks_fail_without_a_developer_id() {
    let mut app: playhound::AppDetails =
        serde_json::from_str(include_str!("../fixtures/live/app.json")).unwrap();
    app.overview.developer_id = Some("1000000000000000001".into());
    let developer_id = checked_developer_id(&Ok(app.clone())).unwrap();
    assert_eq!(developer_id, "1000000000000000001");

    app.overview.developer_id = None;
    let error = checked_developer_id(&Ok(app)).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::UnexpectedResponse);
    let failed = Err(Error::HttpStatus { status: 403 });
    let error = checked_developer_id(&failed).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::HttpStatus);
}
