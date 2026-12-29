use std::net::TcpListener;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use futures_util::TryStreamExt;
use oushodh::{
    Client, Error, ErrorCode, ListParams, LookupErrorCode, ManufacturerParams, MedicineType,
    SearchParams,
};
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

const KEY: &str = "oush_test_123";
const PICTURE: &str = "50d858e0985ecc7f60418aaf0cc5ab587f42c2570a884095a9e8ccacd0f6545c.jpg";

fn client(server: &MockServer) -> Client {
    Client::builder()
        .api_key(KEY)
        .base_url(server.uri())
        .build()
        .unwrap()
}

fn medicine(n: u32) -> Value {
    json!({
        "id": format!("MED-{n:06}"),
        "uuid": format!("01a1ba6f-f4d6-7143-ac84-{n:012}"),
        "brand": "Napa",
        "display_brand": "Napa",
        "category": null,
        "product_name": "Napa 500 mg Tablet",
        "product_image": null,
        "images": [],
        "unit": null,
        "size": null,
        "price": 1.2,
        "price_per": "unit",
        "price_source": "dgda_price",
        "unit_prices": [],
        "prices": {
            "currency": "BDT",
            "unit": { "amount": 1.2, "source": "dgda_price" },
            "sizes": [],
            "strip": { "amount": 12.0, "units": 10, "source": "dgda_price" },
            "packs": [{ "amount": 360.0, "units": null, "label": "30's pack", "source": "dgda_price" }]
        },
        "description_en": null,
        "description_bn": null,
        "dosage_form": "Tablet",
        "strength": "500 mg",
        "generic_name": "Paracetamol",
        "manufacturer": manufacturer(7),
        "last_updated": "2026-11-09T15:27:34Z",
        "dgda_listed": true,
        "medicine_type": "allopathic"
    })
}

fn nov_8() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_794_130_200)
}

fn error_body(code: &str) -> Value {
    json!({ "error": { "code": code, "message": "Something for people" } })
}

#[tokio::test]
async fn meta_sends_the_key_and_user_agent() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/v1/meta"))
        .and(header("authorization", format!("Bearer {KEY}").as_str()))
        .and(header(
            "user-agent",
            concat!("oushodh-rust/", env!("CARGO_PKG_VERSION")),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client": "acme",
            "id_profile": "default",
            "medicines": 58937,
            "last_import": "2026-11-09T15:27:40Z",
            "plan": "team"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let meta = client(&server).meta().await.unwrap();

    assert_eq!(meta.client, "acme");
    assert_eq!(meta.medicines, 58937);
    assert_eq!(meta.last_import.as_deref(), Some("2026-11-09T15:27:40Z"));
    assert_eq!(meta.extra["plan"], "team");
}

#[tokio::test]
async fn list_medicines_full_sends_every_parameter() {
    let server = MockServer::start().await;
    let mut item = medicine(1);

    item["new_field"] = json!("kept");

    Mock::given(method("GET"))
        .and(path("/v1/medicines"))
        .and(query_param("limit", "2"))
        .and(query_param("cursor", "abc"))
        .and(query_param("updated_since", "2026-11-08T09:30:00Z"))
        .and(query_param("q", "napa 500"))
        .and(query_param("generic", "Paracetamol"))
        .and(query_param("form", "Tablet"))
        .and(query_param("manufacturer", "7"))
        .and(query_param("expand", "manufacturer"))
        .and(query_param("view", "full"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [item],
            "next": "def",
            "total": 7
        })))
        .expect(1)
        .mount(&server)
        .await;

    let params = ListParams {
        limit: Some(2),
        cursor: Some("abc".into()),
        updated_since: Some(UNIX_EPOCH + Duration::from_millis(1_794_130_200_750)),
        q: Some("napa 500".into()),
        generic: Some("Paracetamol".into()),
        form: Some("Tablet".into()),
        manufacturer: Some(7),
        expand: Some("manufacturer".into()),
        ..Default::default()
    };
    let page = client(&server).list_medicines_full(&params).await.unwrap();

    assert_eq!(page.total, 7);
    assert_eq!(page.next.as_deref(), Some("def"));
    assert_eq!(page.items[0].id, "MED-000001");
    let maker = page.items[0].manufacturer.as_ref().unwrap();

    assert_eq!(maker.id, 7);
    assert_eq!(maker.name, "Beximco Pharmaceuticals PLC.");
    assert_eq!(maker.names.as_ref().unwrap()[0].name, "Beximco Pharma");
    assert_eq!(maker.about.as_ref().unwrap().paragraphs, ["A maker."]);
    assert_eq!(page.items[0].medicine_type, Some(MedicineType::Allopathic));
    assert_eq!(
        page.items[0].prices.strip.as_ref().unwrap().units,
        Some(10.0)
    );
    assert_eq!(page.items[0].prices.packs[0].units, None);
    assert_eq!(page.items[0].extra["new_field"], "kept");
    assert_eq!(
        page.items[0].last_updated_at(),
        Some(UNIX_EPOCH + Duration::from_secs(1_794_238_054))
    );
}

#[tokio::test]
async fn list_medicines_without_parameters_sends_no_query() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/medicines"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "items": [], "next": null, "total": 0 })),
        )
        .mount(&server)
        .await;

    client(&server)
        .list_medicines(&ListParams::default())
        .await
        .unwrap();

    let requests = server.received_requests().await.unwrap();

    assert_eq!(requests[0].url.query(), None);
}

#[tokio::test]
async fn medicines_pages_to_the_end_and_keeps_the_filters() {
    let server = MockServer::start().await;
    let since = "2026-11-08T09:30:00Z";

    Mock::given(path("/v1/medicines"))
        .and(query_param("updated_since", since))
        .and(query_param_is_missing("cursor"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [medicine(1), medicine(2)],
            "next": "c1",
            "total": 3
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/v1/medicines"))
        .and(query_param("updated_since", since))
        .and(query_param("cursor", "c1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [medicine(3)],
            "next": null,
            "total": 3
        })))
        .expect(1)
        .mount(&server)
        .await;

    let params = ListParams {
        updated_since: Some(nov_8()),
        ..Default::default()
    };
    let all: Vec<_> = client(&server)
        .medicines(params)
        .try_collect()
        .await
        .unwrap();
    let ids: Vec<_> = all.iter().map(|m| m.id.as_str()).collect();

    assert_eq!(ids, ["MED-000001", "MED-000002", "MED-000003"]);
}

#[tokio::test]
async fn medicines_stops_at_the_first_error() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/medicines"))
        .respond_with(ResponseTemplate::new(400).set_body_json(error_body("bad_request")))
        .mount(&server)
        .await;

    let result: Result<Vec<_>, _> = client(&server)
        .medicines(ListParams::default())
        .try_collect()
        .await;

    assert!(matches!(result, Err(Error::BadRequest(_))));
}

#[tokio::test]
async fn search_sends_q_and_limit() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/medicines/search"))
        .and(query_param("q", "napa"))
        .and(query_param("limit", "5"))
        .and(header("authorization", format!("Bearer {KEY}").as_str()))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "items": [medicine(1)], "total": 42 })),
        )
        .expect(1)
        .mount(&server)
        .await;

    let result = client(&server).search("napa", Some(5)).await.unwrap();

    assert_eq!(result.total, 42);
    assert_eq!(result.items.len(), 1);
}

#[tokio::test]
async fn search_with_sends_offset_and_filters() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/medicines/search"))
        .and(query_param("q", "napa"))
        .and(query_param("limit", "10"))
        .and(query_param("offset", "20"))
        .and(query_param("form", "Tablet"))
        .and(query_param("manufacturer", "42"))
        .and(query_param("type", "allopathic"))
        .and(query_param("dgda_listed", "false"))
        .and(query_param("expand", "manufacturer"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [], "total": 0 })))
        .expect(1)
        .mount(&server)
        .await;

    client(&server)
        .search_with(
            "napa",
            &SearchParams {
                limit: Some(10),
                offset: Some(20),
                form: Some("Tablet".into()),
                manufacturer: Some(42),
                medicine_type: Some(MedicineType::Allopathic),
                dgda_listed: Some(false),
                expand: Some("manufacturer".into()),
            },
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn search_without_the_new_arguments_sends_only_q() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/medicines/search"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [], "total": 0 })))
        .expect(2)
        .mount(&server)
        .await;

    client(&server).search("napa", None).await.unwrap();
    client(&server)
        .search_with("napa", &SearchParams::default())
        .await
        .unwrap();

    for request in server.received_requests().await.unwrap() {
        assert_eq!(request.url.query(), Some("q=napa"));
    }
}

#[tokio::test]
async fn list_medicines_sends_type_and_dgda_listed() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/medicines"))
        .and(query_param("type", "herbal"))
        .and(query_param("dgda_listed", "true"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "items": [], "next": null, "total": 0 })),
        )
        .expect(1)
        .mount(&server)
        .await;

    let params = ListParams {
        medicine_type: Some(MedicineType::Herbal),
        dgda_listed: Some(true),
        ..Default::default()
    };

    client(&server).list_medicines(&params).await.unwrap();
}

#[tokio::test]
async fn display_brand_is_read_when_present_null_or_absent() {
    let server = MockServer::start().await;
    let mut priga = medicine(1);
    let mut nulled = medicine(2);
    let mut absent = medicine(3);

    priga["display_brand"] = json!("Priga");
    nulled["display_brand"] = Value::Null;
    absent.as_object_mut().unwrap().remove("display_brand");

    Mock::given(path("/v1/medicines/search"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "items": [priga, nulled, absent], "total": 3 })),
        )
        .mount(&server)
        .await;

    let items = client(&server)
        .search_full("priga", &SearchParams::default())
        .await
        .unwrap()
        .items;
    let shown: Vec<_> = items.iter().map(|m| m.display_brand.as_str()).collect();

    assert_eq!(shown, ["Priga", "", ""]);
    assert!(items.iter().all(|m| !m.extra.contains_key("display_brand")));
}

#[tokio::test]
async fn search_by_barcode_sends_code_and_options() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/medicines/barcode"))
        .and(query_param("code", "036000291452"))
        .and(query_param("limit", "5"))
        .and(query_param("offset", "10"))
        .and(query_param("expand", "manufacturer"))
        .and(header("authorization", format!("Bearer {KEY}").as_str()))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "items": [medicine(1)], "total": 1 })),
        )
        .expect(1)
        .mount(&server)
        .await;

    let result = client(&server)
        .search_by_barcode(
            "036000291452",
            oushodh::BarcodeSearchParams {
                limit: Some(5),
                offset: Some(10),
                expand: Some("manufacturer".into()),
            },
        )
        .await
        .unwrap();

    assert_eq!(result.total, 1);
    assert_eq!(result.items[0].brand, "Napa");
}

#[tokio::test]
async fn get_medicine_reads_the_monograph_and_encodes_the_id() {
    let server = MockServer::start().await;
    let mut detail = medicine(12933);

    detail["monograph"] = json!({
        "source": "source_a",
        "indications": "Fever",
        "composition": null,
        "pharmacology": null,
        "dosage": null,
        "interactions": null,
        "contraindications": null,
        "side_effects": null,
        "pregnancy_lactation": null,
        "precautions": null,
        "overdose": null,
        "storage": null
    });

    Mock::given(path("/v1/medicines/MED-012933"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&detail))
        .expect(1)
        .mount(&server)
        .await;
    let mut bare = medicine(1);

    bare["monograph"] = Value::Null;

    Mock::given(path("/v1/medicines/a%2Fb"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&bare))
        .expect(1)
        .mount(&server)
        .await;

    let got = client(&server).get_medicine("MED-012933").await.unwrap();
    let monograph = got.monograph.as_ref().unwrap();

    assert_eq!(got.product_name, "Napa 500 mg Tablet");
    assert_eq!(monograph.source, "source_a");
    assert_eq!(monograph.indications.as_deref(), Some("Fever"));
    assert!(!got.medicine.extra.contains_key("monograph"));

    let bare = client(&server).get_medicine("a/b").await.unwrap();

    assert!(bare.monograph.is_none());
}

#[tokio::test]
async fn images_need_no_key() {
    let server = MockServer::start().await;
    let file = format!("/v1/images/{PICTURE}");

    Mock::given(path(file.as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_raw(vec![0xff, 0xd8, 0xff], "image/jpeg"))
        .expect(1)
        .mount(&server)
        .await;

    let client = client(&server);
    let bytes = client.get_image(PICTURE).await.unwrap();
    let requests = server.received_requests().await.unwrap();

    assert_eq!(bytes, [0xff, 0xd8, 0xff]);
    assert!(requests[0].headers.get("authorization").is_none());
    assert_eq!(client.image_url(PICTURE), format!("{}{file}", server.uri()));
}

#[tokio::test]
async fn image_url_uses_the_hosted_api_by_default() {
    let client = Client::new(KEY).unwrap();

    assert_eq!(
        client.image_url(PICTURE),
        format!("https://api.oushodh.dev/v1/images/{PICTURE}")
    );
}

#[tokio::test]
async fn a_missing_image_is_not_found() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(404).set_body_json(error_body("not_found")))
        .mount(&server)
        .await;

    let error = client(&server).get_image(PICTURE).await.unwrap_err();

    assert_eq!(error.code(), Some(ErrorCode::NotFound));
}

#[tokio::test]
async fn each_error_family_has_its_variant() {
    let cases = [
        (400, "bad_request"),
        (401, "unauthorized"),
        (403, "plan_expired"),
        (404, "not_found"),
        (429, "rate_limited"),
        (429, "quota_exceeded"),
        (500, "internal"),
        (418, "something_new"),
    ];

    for (status, code) in cases {
        let server = MockServer::start().await;

        Mock::given(path("/v1/meta"))
            .respond_with(ResponseTemplate::new(status).set_body_json(error_body(code)))
            .mount(&server)
            .await;

        let client = Client::builder()
            .api_key(KEY)
            .base_url(server.uri())
            .max_retries(0)
            .build()
            .unwrap();
        let error = client.meta().await.unwrap_err();
        let family = match &error {
            Error::BadRequest(_) => 400,
            Error::Unauthorized(_) => 401,
            Error::Forbidden(_) => 403,
            Error::NotFound(_) => 404,
            Error::RateLimited { .. } => 429,
            Error::Server(_) => 500,
            Error::Api(_) => 418,
            other => panic!("unexpected {other:?}"),
        };
        let api = error.api_error().unwrap();

        assert_eq!(family, status, "{code}");
        assert_eq!(error.status(), Some(status));
        assert_eq!(api.message, "Something for people");
        assert!(!error.to_string().contains(KEY));
        assert!(!format!("{error:?}").contains(KEY));
    }
}

#[tokio::test]
async fn error_codes_are_read_from_the_body() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/medicines/MED-999999"))
        .respond_with(ResponseTemplate::new(403).set_body_json(error_body("plan_expired")))
        .mount(&server)
        .await;
    Mock::given(path("/v1/meta"))
        .respond_with(ResponseTemplate::new(502).set_body_string("<html>bad gateway</html>"))
        .mount(&server)
        .await;

    let client = Client::builder()
        .api_key(KEY)
        .base_url(server.uri())
        .max_retries(0)
        .build()
        .unwrap();

    assert_eq!(
        client.get_medicine("MED-999999").await.unwrap_err().code(),
        Some(ErrorCode::PlanExpired)
    );
    let error = client.meta().await.unwrap_err();

    assert_eq!(error.code(), None);
    assert_eq!(error.api_error().unwrap().message, "HTTP 502");
}

#[tokio::test]
async fn rate_limited_waits_for_retry_after_then_succeeds() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/meta"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("Retry-After", "1")
                .set_body_json(error_body("rate_limited")),
        )
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/v1/meta"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "client": "acme",
            "id_profile": "default",
            "medicines": 1,
            "last_import": null
        })))
        .expect(1)
        .mount(&server)
        .await;

    let started = Instant::now();
    let meta = client(&server).meta().await.unwrap();

    assert!(started.elapsed() >= Duration::from_secs(1));
    assert_eq!(meta.last_import, None);
}

#[tokio::test]
async fn rate_limited_gives_retry_after_when_retries_run_out() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/meta"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("Retry-After", "12")
                .set_body_json(error_body("rate_limited")),
        )
        .expect(1)
        .mount(&server)
        .await;

    let client = Client::builder()
        .api_key(KEY)
        .base_url(server.uri())
        .max_retries(0)
        .build()
        .unwrap();
    let error = client.meta().await.unwrap_err();

    assert_eq!(error.retry_after(), Some(12));
    assert_eq!(error.code(), Some(ErrorCode::RateLimited));
}

#[tokio::test]
async fn quota_exceeded_is_never_retried() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/meta"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("Retry-After", "1500000")
                .set_body_json(error_body("quota_exceeded")),
        )
        .expect(1)
        .mount(&server)
        .await;

    let error = client(&server).meta().await.unwrap_err();

    assert_eq!(error.retry_after(), Some(1_500_000));
    assert_eq!(error.code(), Some(ErrorCode::QuotaExceeded));
}

#[tokio::test]
async fn daily_429_codes_are_never_retried() {
    for (code, expected) in [
        ("daily_page_limit", ErrorCode::DailyPageLimit),
        ("daily_search_limit", ErrorCode::DailySearchLimit),
        ("sweep_paused", ErrorCode::SweepPaused),
        ("daily_limit", ErrorCode::DailyLimit),
    ] {
        let server = MockServer::start().await;

        Mock::given(path("/v1/meta"))
            .respond_with(
                ResponseTemplate::new(429)
                    .insert_header("Retry-After", "40000")
                    .set_body_json(error_body(code)),
            )
            .expect(1)
            .mount(&server)
            .await;

        let error = client(&server).meta().await.unwrap_err();

        assert_eq!(error.retry_after(), Some(40_000));
        assert_eq!(error.code(), Some(expected));
    }
}

#[tokio::test]
async fn the_new_codes_parse_on_their_statuses() {
    for (status, code, expected) in [
        (400, "invalid_cursor", ErrorCode::InvalidCursor),
        (403, "plan_required", ErrorCode::PlanRequired),
        (413, "body_too_large", ErrorCode::BodyTooLarge),
    ] {
        let server = MockServer::start().await;

        Mock::given(path("/v1/meta"))
            .respond_with(ResponseTemplate::new(status).set_body_json(error_body(code)))
            .mount(&server)
            .await;

        let error = client(&server).meta().await.unwrap_err();

        assert_eq!(error.status(), Some(status));
        assert_eq!(error.code(), Some(expected));
    }
}

#[tokio::test]
async fn a_server_error_is_retried_then_succeeds() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/medicines/search"))
        .respond_with(ResponseTemplate::new(503).set_body_json(error_body("internal")))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/v1/medicines/search"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [], "total": 0 })))
        .expect(1)
        .mount(&server)
        .await;

    let result = client(&server).search("napa", None).await.unwrap();

    assert_eq!(result.total, 0);
}

#[tokio::test]
async fn server_errors_stop_after_max_retries() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/meta"))
        .respond_with(ResponseTemplate::new(500).set_body_json(error_body("internal")))
        .expect(3)
        .mount(&server)
        .await;

    let error = client(&server).meta().await.unwrap_err();

    assert!(matches!(error, Error::Server(_)));
}

#[tokio::test]
async fn not_found_is_never_retried() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/medicines/MED-999999"))
        .respond_with(ResponseTemplate::new(404).set_body_json(error_body("not_found")))
        .expect(1)
        .mount(&server)
        .await;

    let error = client(&server)
        .get_medicine("MED-999999")
        .await
        .unwrap_err();

    assert!(matches!(error, Error::NotFound(_)));
}

#[tokio::test]
async fn a_network_error_is_a_network_variant_without_the_key() {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let client = Client::builder()
        .api_key(KEY)
        .base_url(format!("http://127.0.0.1:{port}"))
        .max_retries(1)
        .build()
        .unwrap();
    let error = client.meta().await.unwrap_err();

    assert!(matches!(error, Error::Network(_)), "{error:?}");
    assert!(!error.to_string().contains(KEY));
    assert!(!format!("{error:?}").contains(KEY));
}

#[tokio::test]
async fn a_slow_answer_is_a_timeout() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/meta"))
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_millis(500)))
        .mount(&server)
        .await;

    let client = Client::builder()
        .api_key(KEY)
        .base_url(server.uri())
        .timeout(Duration::from_millis(50))
        .max_retries(0)
        .build()
        .unwrap();
    let error = client.meta().await.unwrap_err();

    assert!(matches!(error, Error::Timeout(_)), "{error:?}");
}

#[tokio::test]
async fn the_key_is_read_from_the_environment() {
    // Only this test touches the variable; every other test passes its key.
    unsafe { std::env::remove_var("OUSHODH_API_KEY") };

    assert!(matches!(Client::from_env(), Err(Error::MissingKey)));

    unsafe { std::env::set_var("OUSHODH_API_KEY", KEY) };

    let client = Client::from_env().unwrap();

    unsafe { std::env::remove_var("OUSHODH_API_KEY") };

    assert!(!format!("{client:?}").contains(KEY));
}

#[test]
fn bad_options_fail_at_construction() {
    assert!(matches!(Client::new(""), Err(Error::MissingKey)));
    assert!(matches!(Client::new("oush_\nabc"), Err(Error::InvalidKey)));
    assert!(matches!(
        Client::builder().api_key(KEY).base_url("not a url").build(),
        Err(Error::InvalidBaseUrl(_))
    ));
    assert!(!format!("{:?}", Client::builder().api_key(KEY)).contains(KEY));
}

#[test]
fn unknown_enum_values_are_kept_as_unknown() {
    let mut item = medicine(1);

    item["medicine_type"] = json!("siddha");

    let parsed: oushodh::Medicine = serde_json::from_value(item).unwrap();

    assert_eq!(parsed.medicine_type, Some(MedicineType::Unknown));
}

#[tokio::test]
async fn list_medicines_sends_the_new_filters_only_when_set() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/medicines"))
        .and(query_param_is_missing("generic"))
        .and(query_param_is_missing("form"))
        .and(query_param_is_missing("manufacturer"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [], "next": null, "total": 0
        })))
        .expect(1)
        .mount(&server)
        .await;

    client(&server)
        .list_medicines(&ListParams::default())
        .await
        .unwrap();
}

#[test]
fn a_medicine_reads_the_short_manufacturer_the_api_sends_by_default() {
    let maker: oushodh::Manufacturer =
        serde_json::from_value(json!({ "id": 7, "name": "Beximco Pharmaceuticals PLC." })).unwrap();

    assert_eq!(
        (maker.id, maker.name.as_str()),
        (7, "Beximco Pharmaceuticals PLC.")
    );
    assert_eq!(maker.names, None);
    assert_eq!(maker.dgda_listed, None);
    assert_eq!(maker.medicines, None);
    assert_eq!(maker.updated_at, None);
    assert_eq!(maker.updated_at_time(), None);
}

fn card(n: u32) -> Value {
    json!({
        "id": format!("MED-{n:06}"),
        "uuid": format!("01a1ba6f-f4d6-7143-ac84-{n:012}"),
        "product_name": "Napa 500 mg Tablet",
        "brand": "Napa",
        "strength": "500 mg",
        "generic_name": "Paracetamol",
        "manufacturer": { "id": 7, "name": "Beximco Pharmaceuticals PLC." },
        "price": 1.2,
        "price_per": "unit",
        "product_image": null,
        "last_updated": "2026-11-09T15:27:34Z"
    })
}

#[tokio::test]
async fn lists_and_search_read_cards_and_whole_records() {
    let server = MockServer::start().await;

    for route in ["/v1/medicines", "/v1/medicines/search"] {
        Mock::given(path(route))
            .and(query_param_is_missing("view"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "items": [card(1), medicine(2)], "next": null, "total": 2
            })))
            .expect(1)
            .mount(&server)
            .await;
    }

    let listed: Vec<_> = client(&server)
        .medicines(Default::default())
        .try_collect()
        .await
        .unwrap();
    let found = client(&server).search("napa", None).await.unwrap().items;

    for items in [listed, found] {
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].price_per.as_deref(), Some("unit"));
        // The card above leaves dosage_form out.
        assert_eq!(items[0].dosage_form, None);
        assert_eq!(items[1].dosage_form.as_deref(), Some("Tablet"));
        assert_eq!(items[1].manufacturer.as_ref().unwrap().id, 7);
    }
}

#[tokio::test]
async fn list_manufacturers_reads_cards() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/manufacturers"))
        .and(query_param_is_missing("view"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [{
                "id": 7,
                "name": "Beximco Pharmaceuticals PLC.",
                "medicine_type": null,
                "medicines": 42,
                "updated_at": "2026-11-09T15:27:34Z"
            }],
            "next": null,
            "total": 1
        })))
        .mount(&server)
        .await;

    let page = client(&server)
        .list_manufacturers(&Default::default())
        .await
        .unwrap();

    assert_eq!((page.items[0].id, page.items[0].medicines), (7, 42));
    assert_eq!(page.items[0].medicine_type, None);
}

#[tokio::test]
async fn full_streams_ask_for_whole_records_on_every_page() {
    let server = MockServer::start().await;

    for (route, item) in [
        ("/v1/medicines", medicine(1)),
        ("/v1/manufacturers", manufacturer(1)),
    ] {
        Mock::given(path(route))
            .and(query_param("view", "full"))
            .and(query_param_is_missing("cursor"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "items": [&item], "next": "c1", "total": 2
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(path(route))
            .and(query_param("view", "full"))
            .and(query_param("cursor", "c1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "items": [&item], "next": null, "total": 2
            })))
            .expect(1)
            .mount(&server)
            .await;
    }

    let client = client(&server);
    let medicines: Vec<_> = client
        .medicines_full(Default::default())
        .try_collect()
        .await
        .unwrap();
    let manufacturers: Vec<_> = client
        .manufacturers_full(Default::default())
        .try_collect()
        .await
        .unwrap();

    assert_eq!((medicines.len(), manufacturers.len()), (2, 2));
}

#[tokio::test]
async fn get_and_lookup_send_expand() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/medicines/MED-000001"))
        .and(query_param("expand", "manufacturer"))
        .respond_with(ResponseTemplate::new(200).set_body_json(medicine(1)))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/medicines/lookup"))
        .and(query_param("expand", "manufacturer"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [] })))
        .expect(1)
        .mount(&server)
        .await;

    let client = client(&server);
    let detail = client
        .get_medicine_with("MED-000001", "manufacturer")
        .await
        .unwrap();

    client
        .lookup_medicines_with(&["MED-000001"], "manufacturer")
        .await
        .unwrap();

    assert_eq!(detail.manufacturer.as_ref().unwrap().medicines, Some(42));
}

#[tokio::test]
async fn medicine_with_null_manufacturer_reads_as_none() {
    let server = MockServer::start().await;
    let mut item = medicine(1);

    item["manufacturer"] = Value::Null;

    Mock::given(path("/v1/medicines"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [item], "next": null, "total": 1
        })))
        .mount(&server)
        .await;

    let page = client(&server)
        .list_medicines(&ListParams::default())
        .await
        .unwrap();

    assert_eq!(page.items[0].manufacturer, None);
}

#[tokio::test]
async fn lookup_medicines_posts_the_refs_and_reads_each_item() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/medicines/lookup"))
        .and(header("authorization", format!("Bearer {KEY}").as_str()))
        .and(header("content-type", "application/json"))
        .and(body_json(json!({ "refs": ["MED-000001", "MED-999999"] })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [
                { "ref": "MED-000001", "medicine": medicine(1) },
                {
                    "ref": "MED-999999",
                    "medicine": null,
                    "error": { "code": "not_found", "message": "No medicine has this ID." }
                }
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = client(&server)
        .lookup_medicines(&["MED-000001", "MED-999999"])
        .await
        .unwrap();

    assert_eq!(result.items.len(), 2);
    assert_eq!(result.items[0].r#ref, "MED-000001");
    assert_eq!(result.items[0].medicine.as_ref().unwrap().id, "MED-000001");
    assert!(result.items[0].error.is_none());
    assert_eq!(result.items[1].r#ref, "MED-999999");
    assert!(result.items[1].medicine.is_none());
    assert_eq!(
        result.items[1].error.as_ref().unwrap().code,
        LookupErrorCode::NotFound
    );
}

#[tokio::test]
async fn lookup_medicines_is_retried_like_a_read() {
    let server = MockServer::start().await;

    Mock::given(method("POST"))
        .and(path("/v1/medicines/lookup"))
        .respond_with(ResponseTemplate::new(500).set_body_json(error_body("internal")))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/medicines/lookup"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [] })))
        .mount(&server)
        .await;

    let result = client(&server)
        .lookup_medicines(&["MED-000001".to_string()])
        .await
        .unwrap();

    assert!(result.items.is_empty());
}

fn manufacturer(id: u32) -> Value {
    json!({
        "id": id,
        "name": "Beximco Pharmaceuticals PLC.",
        "names": [{ "name": "Beximco Pharma", "role": "name" }],
        "dgda_listed": true,
        "address": "Dhaka",
        "licence": null,
        "licence_bio": null,
        "licence_non_bio": "123",
        "licence_valid_until": "2027-06-30",
        "dgda_status": "Active",
        "medicine_type": "allopathic",
        "website": "https://www.example.com",
        "about": { "paragraphs": ["A maker."], "reviewed": false },
        "medicines": 42,
        "updated_at": "2026-11-09T15:27:34Z"
    })
}

#[tokio::test]
async fn list_manufacturers_full_sends_its_parameters_and_reads_a_page() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/v1/manufacturers"))
        .and(query_param("limit", "2"))
        .and(query_param("cursor", "abc"))
        .and(query_param("updated_since", "2026-11-08T09:30:00Z"))
        .and(query_param("view", "full"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [manufacturer(7)], "next": "def", "total": 9
        })))
        .expect(1)
        .mount(&server)
        .await;

    let params = ManufacturerParams {
        limit: Some(2),
        cursor: Some("abc".into()),
        updated_since: Some(nov_8()),
    };
    let page = client(&server)
        .list_manufacturers_full(&params)
        .await
        .unwrap();
    let m = &page.items[0];

    assert_eq!((page.total, page.next.as_deref()), (9, Some("def")));
    assert_eq!(m.id, 7);
    assert_eq!(m.names.as_ref().unwrap()[0].role, "name");
    assert_eq!(m.licence, None);
    assert_eq!(m.licence_non_bio.as_deref(), Some("123"));
    assert_eq!(m.about.as_ref().unwrap().paragraphs, ["A maker."]);
    assert!(!m.about.as_ref().unwrap().reviewed);
    assert_eq!(m.medicines, Some(42));
}

#[tokio::test]
async fn manufacturers_pages_to_the_end() {
    let server = MockServer::start().await;

    Mock::given(path("/v1/manufacturers"))
        .and(query_param_is_missing("cursor"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [manufacturer(1)], "next": "c1", "total": 2
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(path("/v1/manufacturers"))
        .and(query_param("cursor", "c1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [manufacturer(2)], "next": null, "total": 2
        })))
        .expect(1)
        .mount(&server)
        .await;

    let all: Vec<_> = client(&server)
        .manufacturers(Default::default())
        .try_collect()
        .await
        .unwrap();

    assert_eq!(all.iter().map(|m| m.id).collect::<Vec<_>>(), [1, 2]);
}

#[tokio::test]
async fn get_manufacturer_reads_one_and_404_is_not_found() {
    let server = MockServer::start().await;
    let mut bare = manufacturer(7);

    bare["about"] = Value::Null;
    Mock::given(path("/v1/manufacturers/7"))
        .respond_with(ResponseTemplate::new(200).set_body_json(bare))
        .mount(&server)
        .await;
    Mock::given(path("/v1/manufacturers/8"))
        .respond_with(ResponseTemplate::new(404).set_body_json(error_body("not_found")))
        .mount(&server)
        .await;

    let found = client(&server).get_manufacturer(7).await.unwrap();
    let error = client(&server).get_manufacturer(8).await.unwrap_err();

    assert_eq!(found.id, 7);
    assert!(found.about.is_none());
    assert_eq!(error.code(), Some(ErrorCode::NotFound));
}
