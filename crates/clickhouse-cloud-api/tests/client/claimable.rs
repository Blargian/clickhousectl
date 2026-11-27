use clickhouse_cloud_api::Error;
use clickhouse_cloud_api::models::*;
use wiremock::matchers::{basic_auth, body_json, method, path};
use wiremock::{Mock, ResponseTemplate};

use crate::{ok_json, setup};

// ===========================================================================
// Claim
// ===========================================================================

#[tokio::test]
async fn claim_create_posts_an_empty_body_with_basic_auth() {
    let (s, c) = setup().await;

    Mock::given(method("POST"))
        .and(path("/v1/claimable/claim/org-1"))
        .and(basic_auth("key", "secret"))
        .and(body_json(serde_json::json!({})))
        .respond_with(ok_json(serde_json::json!({
            "claimUrl": "https://console.clickhouse.cloud/claim/token-1",
            "expiresAt": "2026-11-28T10:00:00Z"
        })))
        .expect(1)
        .mount(&s)
        .await;

    let claim = c
        .claim_create("org-1", &ClaimPostRequest::default())
        .await
        .unwrap()
        .result
        .unwrap();
    assert_eq!(
        claim.claim_url.as_deref(),
        Some("https://console.clickhouse.cloud/claim/token-1")
    );
    assert_eq!(
        claim.expires_at,
        Some("2026-11-28T10:00:00Z".parse().unwrap())
    );
}

#[tokio::test]
async fn claim_get_reads_a_denied_claim() {
    let (s, c) = setup().await;

    Mock::given(method("GET"))
        .and(path("/v1/claimable/claim/org-1"))
        .and(basic_auth("key", "secret"))
        .respond_with(ok_json(serde_json::json!({
            "status": "denied",
            "reason": "DENIED_BY_USER",
            "claimedAt": null
        })))
        .expect(1)
        .mount(&s)
        .await;

    let status = c.claim_get("org-1").await.unwrap().result.unwrap();
    assert_eq!(status.status.as_deref(), Some("denied"));
    assert_eq!(status.reason.as_deref(), Some("DENIED_BY_USER"));
    assert_eq!(status.claimed_at, None);
}

#[tokio::test]
async fn claim_get_keeps_an_unknown_status() {
    let (s, c) = setup().await;

    Mock::given(method("GET"))
        .and(path("/v1/claimable/claim/org-1"))
        .respond_with(ok_json(serde_json::json!({
            "status": "expired",
            "reason": "SOMETHING_NEW",
            "claimedAt": "2026-11-24T09:30:00Z"
        })))
        .mount(&s)
        .await;

    let status = c.claim_get("org-1").await.unwrap().result.unwrap();
    assert_eq!(status.status.as_deref(), Some("expired"));
    assert_eq!(status.reason.as_deref(), Some("SOMETHING_NEW"));
    assert_eq!(
        status.claimed_at,
        Some("2026-11-24T09:30:00Z".parse().unwrap())
    );
}

#[tokio::test]
async fn claim_get_reports_a_claim_not_started() {
    let (s, c) = setup().await;

    Mock::given(method("GET"))
        .and(path("/v1/claimable/claim/org-1"))
        .respond_with(ResponseTemplate::new(404).set_body_json(serde_json::json!({
            "status": 404,
            "error": "No claim was started."
        })))
        .mount(&s)
        .await;

    let err = c.claim_get("org-1").await.unwrap_err();
    assert!(
        matches!(&err, Error::Api { status: 404, message } if message == "No claim was started."),
        "unexpected error: {err:?}"
    );
}

#[tokio::test]
async fn claim_create_reports_an_already_claimed_organization() {
    let (s, c) = setup().await;

    Mock::given(method("POST"))
        .and(path("/v1/claimable/claim/org-1"))
        .respond_with(ResponseTemplate::new(409).set_body_json(serde_json::json!({
            "status": 409,
            "error": "Organization is already claimed."
        })))
        .expect(1)
        .mount(&s)
        .await;

    let err = c
        .claim_create("org-1", &ClaimPostRequest::default())
        .await
        .unwrap_err();
    assert!(
        matches!(&err, Error::Api { status: 409, message } if message == "Organization is already claimed."),
        "unexpected error: {err:?}"
    );
}
