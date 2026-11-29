# Changelog

All notable changes to this crate are written here. The crate follows
[Semantic Versioning](https://semver.org/).

## 0.2.0 (29 Nov, 2026)

- Removed `Medicine::source_url`. The API no longer sends `source_url`, the page a record was read from.
- Every picture in `product_image` and `images` is one Oushodh keeps, at `/v1/images/<sha256>.<jpg|png|webp>`: a picture can now be PNG or WebP as well as JPEG. The address of a picture at its source is never given.
- `price_source` and each price's and monograph's `source` are `dgda` or `other`.

## 0.1.0 (12 Nov, 2026)

- First version of the Rust SDK for the Oushodh API `/v1`.
- `Client` with an API key, or `OUSHODH_API_KEY`, and options for the base URL, timeout, retries
  and the HTTP client.
- `meta`, `list_medicines`, `medicines` (a stream to the last page), `search`, `get_medicine`,
  `image_url` and `get_image`.
- Typed models for every object in the OpenAPI spec. Fields this version does not know are kept in
  `extra`.
- One `Error` enum with a variant per error family. `429 rate_limited`, `5xx` and network errors are
  tried again. `429 quota_exceeded` returns at once with `retry_after`.
- `updated_since` takes a `SystemTime` and is sent as `YYYY-MM-DDTHH:MM:SSZ`.
