use super::*;
use crate::{
    ErrorKind,
    test_support::fixtures::{app_html, app_root, apps_rpc, rpc_calls},
};

fn app_ids(count: usize) -> Vec<AppId> {
    (0..count)
        .map(|index| AppId::new(format!("com.example.app{index}")).unwrap())
        .collect()
}

/// Runs the operation; `respond` gets each request and returns its outcome.
fn drive(
    app_ids: Vec<AppId>,
    respond: impl FnMut(&HttpRequest) -> Result<String>,
) -> (Vec<Result<AppDetails>>, Vec<HttpRequest>) {
    drive_operation(AppsOperation::new(app_ids, Locale::default()), respond)
}

fn drive_without_fallback(
    app_ids: Vec<AppId>,
    respond: impl FnMut(&HttpRequest) -> Result<String>,
) -> (Vec<Result<AppDetails>>, Vec<HttpRequest>) {
    let operation = AppsOperation::new(app_ids, Locale::default()).web_page_fallback(false);
    drive_operation(operation, respond)
}

fn drive_operation(
    mut operation: AppsOperation,
    mut respond: impl FnMut(&HttpRequest) -> Result<String>,
) -> (Vec<Result<AppDetails>>, Vec<HttpRequest>) {
    let mut requests = Vec::new();
    while let Some(request) = operation.next_request() {
        let outcome = respond(&request);
        requests.push(request);
        operation.accept(outcome).unwrap();
    }
    (operation.finish(), requests)
}

fn kinds(apps: &[Result<AppDetails>]) -> Vec<Option<ErrorKind>> {
    apps.iter()
        .map(|app| app.as_ref().err().map(Error::kind))
        .collect()
}

fn is_page(request: &HttpRequest) -> bool {
    request.path == "/store/apps/details"
}

#[test]
fn splits_many_applications_into_batches_and_keeps_their_order() {
    let ids = app_ids(120);
    let (apps, requests) = drive(ids.clone(), |request| {
        let count = rpc_calls(request).len();
        Ok(apps_rpc(
            (0..count).rev().map(|index| (index, Ok(app_root()))),
        ))
    });
    let sizes: Vec<_> = requests.iter().map(|r| rpc_calls(r).len()).collect();
    assert_eq!(sizes, [50, 50, 20]);
    assert_eq!(
        rpc_calls(&requests[1])[0].1[5],
        serde_json::json!([["com.example.app50", 7]])
    );
    let returned: Vec<_> = apps
        .into_iter()
        .map(|app| app.unwrap().overview.app_id)
        .collect();
    assert_eq!(returned, ids);
}

#[test]
fn no_applications_need_no_request() {
    let (apps, requests) = drive(Vec::new(), |_| unreachable!());
    assert_eq!(apps.len(), 0);
    assert_eq!(requests, Vec::new());
}

#[test]
fn a_missing_application_is_final_and_does_not_affect_the_others() {
    let (apps, requests) = drive(app_ids(2), |_| {
        Ok(apps_rpc([(0, Err(5)), (1, Ok(app_root()))]))
    });
    assert_eq!(apps[0].as_ref().unwrap_err().kind(), ErrorKind::NotFound);
    assert!(apps[1].is_ok());
    assert_eq!(requests.len(), 1);
}

#[test]
fn refused_calls_fall_back_to_the_page_of_each_application() {
    let (apps, requests) = drive(app_ids(3), |request| {
        if is_page(request) {
            return Ok(app_html());
        }
        Ok(apps_rpc([(0, Err(3)), (1, Ok(app_root())), (2, Err(13))]))
    });
    assert!(apps.iter().all(Result::is_ok));
    assert_eq!(requests.len(), 3);
    for (request, id) in requests[1..]
        .iter()
        .zip(["com.example.app0", "com.example.app2"])
    {
        assert!(is_page(request));
        assert!(request.query.contains(&("id".into(), id.into())));
    }
}

#[test]
fn a_refused_request_falls_back_and_the_page_decides_what_exists() {
    let mut pages = 0;
    let (apps, _) = drive(app_ids(3), |request| {
        if !is_page(request) {
            return Err(Error::HttpStatus { status: 400 });
        }
        pages += 1;
        match pages {
            1 => Err(Error::HttpStatus { status: 404 }),
            2 => Ok("<html></html>".to_owned()),
            _ => Ok(app_html()),
        }
    });
    assert_eq!(apps[0].as_ref().unwrap_err().kind(), ErrorKind::NotFound);
    assert_eq!(
        apps[1].as_ref().unwrap_err().kind(),
        ErrorKind::UnexpectedResponse
    );
    assert!(apps[2].is_ok());
}

#[test]
fn a_refused_batch_does_not_change_how_the_next_one_is_requested() {
    let (apps, requests) = drive(app_ids(51), |request| {
        if is_page(request) {
            Ok(app_html())
        } else if rpc_calls(request).len() == 50 {
            Err(Error::HttpStatus { status: 500 })
        } else {
            Ok(apps_rpc([(0, Ok(app_root()))]))
        }
    });
    assert!(apps.iter().all(Result::is_ok));
    assert_eq!(requests.iter().filter(|r| is_page(r)).count(), 50);
    assert!(!is_page(requests.last().unwrap()));
}

#[test]
fn a_blocked_client_stops_after_three_refused_requests() {
    let (apps, requests) = drive(app_ids(1000), |_| Err(Error::HttpStatus { status: 403 }));
    assert_eq!(requests.len(), 3);
    assert_eq!(kinds(&apps), vec![Some(ErrorKind::HttpStatus); 1000]);
}

#[test]
fn refusals_count_only_in_a_row_and_a_missing_page_is_an_answer() {
    let mut pages = 0;
    let (apps, requests) = drive(app_ids(6), |request| {
        if !is_page(request) {
            return Err(Error::HttpStatus { status: 400 });
        }
        pages += 1;
        match pages {
            1 | 3 | 5 => Err(Error::HttpStatus { status: 500 }),
            2 => Err(Error::HttpStatus { status: 404 }),
            _ => Ok(app_html()),
        }
    });
    assert_eq!(requests.len(), 7);
    assert_eq!(
        kinds(&apps),
        [
            Some(ErrorKind::HttpStatus),
            Some(ErrorKind::NotFound),
            Some(ErrorKind::HttpStatus),
            None,
            Some(ErrorKind::HttpStatus),
            None
        ]
    );
}

#[test]
fn connection_failures_limits_and_blocks_stop_requests_and_keep_finished_results() {
    for error in [
        Error::RateLimited { retry_after: None },
        Error::Blocked,
        Error::Transport {
            message: "timed out".into(),
        },
    ] {
        let kind = error.kind();
        let (apps, requests) = drive(app_ids(120), |request| match rpc_calls(request).len() {
            50 if rpc_calls(request)[0].1[5][0][0] == "com.example.app0" => {
                Ok(apps_rpc((0..50).map(|index| (index, Ok(app_root())))))
            }
            _ => Err(error.clone()),
        });
        assert_eq!(requests.len(), 2);
        let mut expected = vec![None; 50];
        expected.resize(120, Some(kind));
        assert_eq!(kinds(&apps), expected);

        // The same during the fallback: the first application has its answer.
        let (apps, requests) = drive(app_ids(3), |request| {
            if is_page(request) {
                Err(error.clone())
            } else {
                Ok(apps_rpc([(0, Ok(app_root())), (1, Err(3)), (2, Err(3))]))
            }
        });
        assert_eq!(requests.len(), 2);
        assert_eq!(kinds(&apps), [None, Some(kind), Some(kind)]);
    }
}

#[test]
fn an_oversized_response_fails_only_its_own_applications() {
    let oversized = Error::ResponseTooLarge { limit: 1 };
    let (apps, requests) = drive(app_ids(51), |request| {
        if rpc_calls(request).len() == 50 {
            Err(oversized.clone())
        } else {
            Ok(apps_rpc([(0, Ok(app_root()))]))
        }
    });
    assert_eq!(requests.len(), 2);
    let mut expected = vec![Some(ErrorKind::ResponseTooLarge); 50];
    expected.push(None);
    assert_eq!(kinds(&apps), expected);

    let (apps, _) = drive(app_ids(2), |request| {
        if is_page(request) {
            Err(oversized.clone())
        } else {
            Ok(apps_rpc([(0, Err(3)), (1, Ok(app_root()))]))
        }
    });
    assert_eq!(kinds(&apps), [Some(ErrorKind::ResponseTooLarge), None]);
}

#[test]
fn without_the_fallback_each_application_keeps_the_error_of_its_own_call() {
    let (apps, requests) = drive_without_fallback(app_ids(5), |_| {
        Ok(apps_rpc([
            (0, Ok(app_root())),
            (1, Err(5)),
            (2, Err(13)),
            // An answer in an unknown format, and none at all for the last one.
            (3, Ok(serde_json::json!([]))),
        ]))
    });
    assert_eq!(requests.len(), 1);
    assert_eq!(
        kinds(&apps),
        [
            None,
            Some(ErrorKind::NotFound),
            Some(ErrorKind::RpcStatus),
            Some(ErrorKind::UnexpectedResponse),
            Some(ErrorKind::UnexpectedResponse),
        ]
    );
    assert!(matches!(apps[2], Err(Error::RpcStatus { code: 13, .. })));
}

#[test]
fn without_the_fallback_a_refused_request_fails_only_its_own_applications() {
    for error in [
        Error::HttpStatus { status: 404 },
        Error::Parse {
            operation: "HTTP",
            message: "response is not valid UTF-8".into(),
        },
    ] {
        let (apps, requests) = drive_without_fallback(app_ids(51), |request| {
            if rpc_calls(request).len() == 50 {
                Err(error.clone())
            } else {
                Ok(apps_rpc([(0, Ok(app_root()))]))
            }
        });
        assert_eq!(requests.len(), 2);
        let mut expected = vec![Some(error.kind()); 50];
        expected.push(None);
        assert_eq!(kinds(&apps), expected);
    }
}

#[test]
fn without_the_fallback_a_blocked_client_still_stops_after_three_requests() {
    let (apps, requests) =
        drive_without_fallback(app_ids(1000), |_| Err(Error::HttpStatus { status: 403 }));
    assert_eq!(requests.len(), 3);
    assert_eq!(kinds(&apps), vec![Some(ErrorKind::HttpStatus); 1000]);
}
