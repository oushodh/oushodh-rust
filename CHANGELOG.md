# Changelog

All notable changes to this crate are written here. The crate follows
[Semantic Versioning](https://semver.org/).

## 0.7.0 (29 Dec, 2026)

- Breaking: `list_medicines`, `medicines`, `search` and `search_with` give the new `MedicineCard`, and `list_manufacturers` and `manufacturers` the new `ManufacturerCard`: the short records the API sends by default. API spec 1.20.0. Version 0.6.0 cannot decode them.
- Breaking: `Page` and `SearchResult` take the type of their items, such as `Page<MedicineCard>`. `Page<ManufacturerCard>` replaces `ManufacturerPage`.
- Breaking: `Manufacturer::names` is an `Option`: `None` when the API leaves it out.
- Breaking: `ListParams` and `SearchParams` gain `expand`. `manufacturer` gives the whole manufacturer, on a paid plan.
- Added `list_medicines_full`, `medicines_full`, `search_full`, `list_manufacturers_full` and `manufacturers_full` for whole records, on a paid plan.
- Added `get_medicine_with` and `lookup_medicines_with`, which take `expand`.

How to upgrade: `brand`, `strength`, `dosage_form`, `price`, `price_per`, `product_image` and the IDs are on the card.
For more, get one medicine with `get_medicine`, or call the `_full` method on a paid plan.

- `ErrorCode::DailySearchLimit`: a free or test key reached its searches for the day. It is not retried.
- Docs: the barcode call is in the list of methods, and the README says manufacturers.

## 0.6.0 (22 Dec, 2026)

- Fixed: every answer with a medicine that has a manufacturer failed to decode. On a medicine the API sends only the
  manufacturer's `id` and `name`, unless the request asks for `expand=manufacturer`.
- Breaking: `Manufacturer::dgda_listed`, `medicines` and `updated_at` are `Option`s: `None` when the API leaves them out.

## 0.5.0 (21 Dec, 2026)

- Added `search_with` and `SearchParams`: `offset` pages through the matches, and `form`, `manufacturer`, `medicine_type` and `dgda_listed` filter them. `search` is unchanged.
- `ListParams` gains `medicine_type` and `dgda_listed`, sent only when set.
- Added `Medicine::display_brand`: the brand to show people. The API never sends null.
- Add `search_by_barcode` for exact GTIN lookup with paging and manufacturer expansion.
- `ErrorCode` gained `InvalidCursor`, `PlanRequired`, `BodyTooLarge`, `DailyPageLimit`, `SweepPaused`, `DailyLimit` and `Busy`.
- Docs: the free plan is 300 requests a month, pages and lookups hold at most 10 items, and `daily_page_limit`, `sweep_paused` and `daily_limit` are never retried.

## 0.4.0 (2 Dec, 2026)

- Breaking: `Medicine::manufacturer` is now `Option<Manufacturer>`, the same object `get_manufacturer` answers, or `None`
  when a medicine has no manufacturer. Read its name with `manufacturer.as_ref().map(|m| m.name.as_str())`.
- Breaking: removed `Medicine::manufacturer_id`. Read `manufacturer.id` instead. The `ListParams::manufacturer` filter
  still takes the ID.

## 0.3.0 (2 Dec, 2026)

- Added `Medicine::manufacturer_id`, the ID to pass to `get_manufacturer`.
- `ListParams` gained `generic`, `form` and `manufacturer`: they list the medicines with that generic name, in that
  dosage form, or of that manufacturer. They are sent only when set, and `medicines()` keeps them on every page.
- Added `lookup_medicines(refs)`, which looks up 1 to 100 medicines by ID in one `POST /v1/medicines/lookup`. Each ref
  counts as one request. A ref that names no medicine comes back as an item with an `error`, not as an `Err`.
- Added `list_manufacturers`, `manufacturers` (a stream to the last page) and `get_manufacturer`, with `Manufacturer`,
  `ManufacturerName`, `ManufacturerAbout`, `ManufacturerPage`, `ManufacturerParams`, `LookupResult`, `LookupItem`,
  `LookupError` and `LookupErrorCode`.
- Removed `ErrorCode::PlanLimit`. The API no longer sends `plan_limit`; a code this version does not know still reads
  as `ErrorCode::Unknown`.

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
