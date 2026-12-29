# Oushodh Rust SDK

The official Rust client for the Oushodh API.

[![CI](https://github.com/oushodh/oushodh-rust/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/oushodh/oushodh-rust/actions/workflows/ci.yml)
[![Licence: MIT](https://img.shields.io/github/license/oushodh/oushodh-rust)](LICENSE)
[![crates.io](https://img.shields.io/crates/v/oushodh)](https://crates.io/crates/oushodh)
[![docs.rs](https://img.shields.io/docsrs/oushodh)](https://docs.rs/oushodh)
[![Rust 1.85+](https://img.shields.io/badge/rust-1.85%2B-ce422b)](https://www.rust-lang.org/)

## What Oushodh is

Oushodh serves Bangladesh medicine data over a REST API: brands, generics, prices and manufacturers. Make a key in the
member portal at [app.oushodh.dev](https://app.oushodh.dev), and read the docs at
[oushodh.dev/docs](https://oushodh.dev/docs).

The SDK is an async client on [reqwest](https://crates.io/crates/reqwest) with rustls. It needs Rust 1.85 or newer.

## Install

Install it from crates.io. Add it to `Cargo.toml`, with Tokio to run it and `futures-util` to read the paging stream:

```toml
[dependencies]
oushodh = "0.7"
futures-util = "0.3"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

## Quickstart

Sign up at [app.oushodh.dev/sign-up](https://app.oushodh.dev/sign-up) with your email or Google. A new account starts
free: one key on a test app, 300 requests a month and 10 a minute. On the API keys page, add a test app, then make a
key for it. A key starts with `oush_` and is shown once. Keep it on your server: never put it in a web page or a
mobile app. A production app needs a plan; plans start at $5 a month ([pricing](https://oushodh.dev/pricing)).

```sh
export OUSHODH_API_KEY=oush_...
```

```rust,no_run
use oushodh::Client;

#[tokio::main]
async fn main() -> oushodh::Result<()> {
    let client = Client::from_env()?; // reads OUSHODH_API_KEY

    let result = client.search("paracetamol", Some(5)).await?;

    for medicine in &result.items {
        println!("{} {}", medicine.id, medicine.product_name);
    }

    let medicine = client.get_medicine("MED-012933").await?;
    let unit = medicine.prices.unit.as_ref().map(|u| u.amount);

    println!("{}: {unit:?} BDT a unit", medicine.product_name);

    Ok(())
}
```

`Client::new("oush_...")` takes the key directly. With no key and no `OUSHODH_API_KEY`, both return
`Error::MissingKey`.

| Method                            | Route                              | Returns                                |
| --------------------------------- | ---------------------------------- | -------------------------------------- |
| `meta()`                          | `GET /v1/meta`                     | `Result<Meta>`                         |
| `list_medicines(&params)`         | `GET /v1/medicines`                | `Result<Page<MedicineCard>>`           |
| `medicines(params)`               | `GET /v1/medicines`, each page     | a stream of `Result<MedicineCard>`     |
| `search(q, limit)`                | `GET /v1/medicines/search`         | `Result<SearchResult<MedicineCard>>`   |
| `search_with(q, &params)`         | `GET /v1/medicines/search`         | `Result<SearchResult<MedicineCard>>`   |
| `search_by_barcode(code, params)` | `GET /v1/medicines/barcode`        | `Result<SearchResult<Medicine>>`       |
| `lookup_medicines(&refs)`         | `POST /v1/medicines/lookup`        | `Result<LookupResult>`                 |
| `list_manufacturers(&params)`     | `GET /v1/manufacturers`            | `Result<Page<ManufacturerCard>>`       |
| `manufacturers(params)`           | `GET /v1/manufacturers`, each page | a stream of `Result<ManufacturerCard>` |
| `get_manufacturer(id)`            | `GET /v1/manufacturers/{id}`       | `Result<Manufacturer>`                 |
| `get_medicine(ref)`               | `GET /v1/medicines/{ref}`          | `Result<MedicineDetail>`               |
| `image_url(file)`                 | none                               | the picture's address                  |
| `get_image(file)`                 | `GET /v1/images/{file}`            | `Result<Vec<u8>>`, the bytes           |

`meta()` names your account and counts the medicines your plan reads. Call it to check that a key works.

`get_medicine()` takes an ID in any profile, an old ID or a UUID. The answer always carries the medicine's current
ID, and its `monograph`.

Fields keep their API names, such as `product_name`. A value no source gives is `None`. `/v1` only gains fields, and
fields this version does not know are kept in each object's `extra` map.

## Short and whole records

Lists and name search give a short record for each medicine, a `MedicineCard`: `id`, `uuid`, `product_name`, `brand`,
`strength`, `dosage_form`, `generic_name`, `manufacturer`, `price`, `price_per`, `product_image` and `last_updated`.
Never show `price` without `price_per`. A `ManufacturerCard` has `id`, `name`, `medicine_type`, `medicines` and
`updated_at`.

`get_medicine()`, `lookup_medicines()` and `search_by_barcode()` give whole medicines on every plan. On a paid plan
`list_medicines_full()`, `medicines_full()`, `search_full()`, `list_manufacturers_full()` and `manufacturers_full()`
give whole records. They take the same params. A free key gets `403 plan_required`.

A medicine's `manufacturer` has its `id` and `name`; its other fields are `None`. On a paid plan, `expand` set to
`manufacturer` gives the whole manufacturer.

```rust,no_run
use oushodh::SearchParams;

# async fn run(client: oushodh::Client) -> oushodh::Result<()> {
let params = SearchParams { expand: Some("manufacturer".into()), ..Default::default() };
let whole = client.search_full("napa", &params).await?;
let one = client.get_medicine_with("MED-012933", "manufacturer").await?;
let many = client.lookup_medicines_with(&["MED-012933"], "manufacturer").await?;
# let _ = (whole, one, many);
# Ok(())
# }
```

## Search by barcode

Use `search_by_barcode` for exact GTIN lookup. Pass the digits as a string to preserve leading zeroes. The API validates the check digit and returns reviewed package matches only. `limit` is 1 to 10 (default 10), and `offset` defaults to 0. `expand=manufacturer` needs a paid plan: a free key gets `403 plan_required`.

```rust
# async fn run(client: oushodh::Client) -> oushodh::Result<()> {
let result = client.search_by_barcode("036000291452", oushodh::BarcodeSearchParams {
    limit: Some(5),
    offset: Some(10),
    expand: None,
}).await?;
# Ok(())
# }
```

The result uses the same `items` and `total` shape as medicine search. A match identifies a product/package; it does not verify a particular pack's authenticity, batch, or expiry.

## Paging

`list_medicines()` returns one page: `items`, `next` and `total`. Pass `next` back as `cursor` for the next page.
`next` is `None` on the last page. `limit` is 1 to 10, and 10 when you leave it out. A bigger number returns 10.

```rust,no_run
use oushodh::ListParams;

# async fn run(client: oushodh::Client) -> oushodh::Result<()> {
let mut params = ListParams { limit: Some(10), ..Default::default() };

loop {
    let page = client.list_medicines(&params).await?;

    for medicine in &page.items {
        println!("{} {}", medicine.id, medicine.product_name);
    }

    match page.next {
        Some(next) => params.cursor = Some(next),
        None => break,
    }
}
# Ok(())
# }
```

`medicines()` does the same for you. It is a stream that yields every medicine and follows `next` to the end:

```rust,no_run
use futures_util::TryStreamExt;
use oushodh::ListParams;

# async fn run(client: oushodh::Client) -> oushodh::Result<()> {
let mut all = client.medicines(ListParams { limit: Some(10), ..Default::default() });

while let Some(medicine) = all.try_next().await? {
    println!("{} {}", medicine.id, medicine.product_name);
}
# Ok(())
# }
```

### Filters

`ListParams` also filters the list. Each filter is sent only when set, and they combine with each other, with `q` and
with `updated_since`. `medicines()` keeps them on every page.

- `generic`: the medicines with this generic name, written as `generic_name` gives it; any case.
- `form`: the medicines in this dosage form, written as `dosage_form` gives it; any case.
- `manufacturer`: the medicines of this manufacturer, by `manufacturer.id`. A division's medicines count under its
  company.
- `medicine_type`: the medicines of one system, as a `MedicineType`.
- `dgda_listed`: `Some(true)` keeps medicines on the DGDA register, `Some(false)` those not on it.

```rust,no_run
use oushodh::ListParams;

# async fn run(client: oushodh::Client) -> oushodh::Result<()> {
let page = client
    .list_medicines(&ListParams {
        generic: Some("Paracetamol".into()),
        form: Some("Tablet".into()),
        manufacturer: Some(7),
        ..Default::default()
    })
    .await?;
# let _ = page;
# Ok(())
# }
```

`search_with` takes `SearchParams`: `limit` (1 to 10, default 10), `offset` and the filters `form`, `manufacturer`,
`medicine_type` and `dgda_listed`. Page on by adding `limit` to `offset`.

```rust,no_run
use oushodh::{MedicineType, SearchParams};

# async fn run(client: oushodh::Client) -> oushodh::Result<()> {
let result = client
    .search_with(
        "napa",
        &SearchParams {
            limit: Some(10),
            offset: Some(10),
            medicine_type: Some(MedicineType::Allopathic),
            dgda_listed: Some(true),
            ..Default::default()
        },
    )
    .await?;
# let _ = result;
# Ok(())
# }
```

`Medicine::display_brand` is the brand to show people. It is `brand` when nothing needed a change.

## Look up many medicines

`lookup_medicines()` takes 1 to 10 refs, each an ID in any profile, an old ID or a UUID, and answers one item per ref
in the order sent. The answer leaves out the monograph: call `get_medicine()` for that. The API answers `400` for none
or more than 10 refs.

A ref that names no medicine is not an `Err`. Its item has `medicine` set to `None` and an `error` whose `code` is
`LookupErrorCode::NotFound`, or `Ambiguous` when a display ID is in more than one profile (send the UUID).

Each ref counts as one request against the minute and the month, so a batch fits in what is left or is refused whole.

```rust,no_run
# async fn run(client: oushodh::Client) -> oushodh::Result<()> {
let result = client
    .lookup_medicines(&["MED-012933", "MED-999999"])
    .await?;

for item in &result.items {
    match (&item.medicine, &item.error) {
        (Some(medicine), _) => println!("{} {}", item.r#ref, medicine.product_name),
        (None, Some(error)) => println!("{} {:?}: {}", item.r#ref, error.code, error.message),
        (None, None) => {}
    }
}
# Ok(())
# }
```

## Manufacturers

`manufacturer` on a medicine holds the `id` and `name` (`Option<Manufacturer>`, `None` when no manufacturer is
linked; the other fields are `None` without `expand`), under its DGDA register name: read `medicine.manufacturer.as_ref().map(|m| m.name.as_str())`.
`get_manufacturer()`, on a paid plan, reads the whole object by ID, and a missing ID is `Error::NotFound`.
`list_manufacturers()` pages like `list_medicines()`: `limit` 1 to 10 (10 by default), `cursor`, and `updated_since`.
Only manufacturers with at least one medicine are listed, in ID order. `manufacturers()` is the stream that follows
`next` to the end.

```rust,no_run
use futures_util::TryStreamExt;
use oushodh::ManufacturerParams;

# async fn run(client: oushodh::Client) -> oushodh::Result<()> {
let manufacturer = client.get_manufacturer(7).await?;
println!("{}: {:?} medicines", manufacturer.name, manufacturer.medicines);

let mut all = client.manufacturers(ManufacturerParams { limit: Some(10), ..Default::default() });

while let Some(manufacturer) = all.try_next().await? {
    println!("{} {}", manufacturer.id, manufacturer.name);
}
# Ok(())
# }
```

On the whole record, `names` lists the divisions (`role` `division`) and other spellings (`role` `name`) linked to the
company. `about` is a short profile, or `None`; while `about.reviewed` is `false`, no person has checked the text.
Every other field is `None` when the DGDA list does not give it.

## Keeping a copy in sync

Copy every medicine once, then fetch only what changed.

1. The first sync pages through every medicine and keeps the newest `last_updated`.
2. Each later sync passes that time as `updated_since` and pages to the end. It gets the medicines changed at or after
   that time, oldest change first.

```rust,no_run
use std::time::SystemTime;

use futures_util::TryStreamExt;
use oushodh::ListParams;

# async fn run(client: oushodh::Client, saved: Option<SystemTime>) -> oushodh::Result<()> {
let mut newest = saved; // None on the first sync
let mut changed = client.medicines(ListParams {
    limit: Some(10),
    updated_since: saved,
    ..Default::default()
});

while let Some(medicine) = changed.try_next().await? {
    // Insert or update by medicine.uuid here.
    newest = newest.max(medicine.last_updated_at());
}
// Save `newest` for the next sync.
# Ok(())
# }
```

- `updated_since` is a `SystemTime`. The client sends it in UTC, to the whole second, such as `2026-11-08T09:30:00Z`.
  `last_updated_at()` reads a medicine's `last_updated` as a `SystemTime`.
- "At or after" means a change in the same second is never missed. The medicine that set the time comes back once
  more, so save by `uuid`.
- Store `uuid` as the key: it never changes. Show `id` to people.
- Medicines are never deleted and IDs are never reused, so a sync never has to remove one.

## Images

`product_image` is the address of the medicine's picture, or `None`. On a whole medicine,
`images` lists every picture, `product_image` first. An address under `/v1/images/` is a copy Oushodh keeps. It needs no key, so an `<img>` tag can show it, and it
never changes. Any other address belongs to the source, and it can move or be removed.

`get_image()` takes the file name, not the whole address, and sends no key:

```rust,no_run
# async fn run(client: oushodh::Client, medicine: oushodh::MedicineDetail) -> oushodh::Result<()> {
if let Some(url) = &medicine.product_image {
    if let Some(file) = url.strip_prefix(&client.image_url("")) {
        let jpeg: Vec<u8> = client.get_image(file).await?;
        # let _ = jpeg;
    }
}
# Ok(())
# }
```

`image_url(file)` builds the address of a file:

```rust
let client = oushodh::Client::new("oush_test_123")?;
let file = "50d858e0985ecc7f60418aaf0cc5ab587f42c2570a884095a9e8ccacd0f6545c.jpg";

assert_eq!(client.image_url(file), format!("https://api.oushodh.dev/v1/images/{file}"));
# assert_eq!(client.image_url(""), "https://api.oushodh.dev/v1/images/");
# Ok::<(), oushodh::Error>(())
```

## Errors

Every call returns `oushodh::Result<T>`. An error answer from the API carries its HTTP status, a `code` and a
`message`. Match on the variant or on `code()`, never on the message: the message is for people and may change.

| Variant               | Status | `code()`                                                              |
| --------------------- | ------ | --------------------------------------------------------------------- |
| `Error::BadRequest`   | 400    | `BadRequest` or `InvalidCursor`                                       |
| `Error::Unauthorized` | 401    | `Unauthorized`                                                        |
| `Error::Forbidden`    | 403    | `PlanRequired` or `PlanExpired`                                       |
| `Error::NotFound`     | 404    | `NotFound`                                                            |
| `Error::RateLimited`  | 429    | `RateLimited`, `QuotaExceeded`, `DailyPageLimit`, `DailySearchLimit`, `SweepPaused` or `DailyLimit` |
| `Error::Server`       | 5xx    | `Internal` or `Busy`                                                  |
| `Error::Api`          | other  | any, such as `BodyTooLarge` on `413`                                  |
| `Error::Timeout`      | none   | none: the request took too long    |
| `Error::Network`      | none   | none: the request could not be sent |
| `Error::Decode`       | none   | none: the answer was not the JSON expected |

Building a client can also fail with `Error::MissingKey`, `Error::InvalidKey` or `Error::InvalidBaseUrl`. When an
error body is not JSON, `code()` is `None` and the message is `HTTP <status>`. No error, and no `Debug` output of the
client, ever holds the key.

```rust,no_run
use oushodh::{Error, ErrorCode};

# async fn run(client: oushodh::Client) -> oushodh::Result<()> {
match client.get_medicine("MED-999999").await {
    Ok(medicine) => println!("{}", medicine.product_name),
    Err(Error::NotFound(_)) => println!("No medicine has that ID."),
    Err(e) if e.code() == Some(ErrorCode::PlanExpired) => println!("The account has no active plan."),
    Err(e) => return Err(e),
}
# Ok(())
# }
```

## Retries and rate limits

Your plan sets how many requests each key may make in a minute (60 a minute on Developer). It also sets how many
requests your account may make in a month. See [Rate limits](https://oushodh.dev/docs/rate-limits).

An account with no plan is on the free tier: test apps only, one key, 10 requests a minute and 300 a month for the
whole account. On a plan, a test app's keys run at 10 a minute and share the plan's monthly requests.

- Over the minute's limit, the API answers `429 rate_limited`. The `Retry-After` header says how many seconds to wait.
  The client waits that long and tries again, up to `max_retries` times. After that it returns
  `Error::RateLimited`, with the seconds in `retry_after()`.
- When the month's requests are used up, the API answers `429 quota_exceeded` until the next month. The client never
  retries it. It returns `Error::RateLimited` at once, and `retry_after()` counts the seconds to the next month.
- `429 daily_page_limit`, `429 daily_search_limit`, `429 sweep_paused` and `429 daily_limit` are not retried either.
  `retry_after()` counts the seconds to midnight in Asia/Dhaka, up to 86,400. Stop, and read again the next day.
- After a `5xx`, a network error or a timeout, the client backs off and tries again, up to `max_retries` times. Each
  wait is about twice the last, with a random part.
- The client never retries a `400`, `401`, `403` or `404`: the same request gets the same answer.

Every call is a read, including `lookup_medicines()` (a `POST`), so a retry is always safe.

## Plans

Every plan reads every medicine: lists, search, lookups by ID, images and `updated_since` sync. Plans differ in
requests a month, requests a minute per key, the number of API keys, and how many production apps the plan allows
(Developer 1, Team up to 5, Custom as agreed in writing). A production app over the limit gets `403 app_limit`
from the portal. Manufacturer endpoints and `expand` need a paid plan: a free key gets `403 plan_required`.

A `403 plan_expired` means the account's plan has ended, or a production app's key has no plan: the free tier runs test
apps only. The client returns `Error::Forbidden` with `code()` `Some(ErrorCode::PlanExpired)`. A code this version does
not know reads as `ErrorCode::Unknown`.

## Configuration

`Client::builder()` sets options:

```rust,no_run
use std::time::Duration;

let client = oushodh::Client::builder()
    .api_key("oush_...")
    .timeout(Duration::from_secs(10))
    .max_retries(3)
    .build()?;
# Ok::<(), oushodh::Error>(())
```

| Option        | Default                   | What it does                                                         |
| ------------- | ------------------------- | -------------------------------------------------------------------- |
| `api_key`     | `OUSHODH_API_KEY`         | Your API key.                                                        |
| `base_url`    | `https://api.oushodh.dev` | Where the API is.                                                    |
| `timeout`     | 30 seconds                | How long one request may take.                                       |
| `max_retries` | `2`                       | Retries after a `429 rate_limited`, a `5xx`, a timeout or a network error. |
| `http_client` | a new `reqwest::Client`   | Your own `reqwest::Client`.                                          |

The client is cheap to clone. Clones share one connection pool. In your own tests, point `base_url` at a local mock
server.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

`cargo test` also compiles every code sample in this README. The tests use a local mock server. They never call the
API.

## Licence

MIT. Copyright Oushodh. See [LICENSE](LICENSE).
