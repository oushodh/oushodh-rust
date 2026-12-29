use std::sync::Arc;
use std::time::{Duration, SystemTime};

use futures_util::stream::{self, BoxStream, StreamExt, TryStreamExt};
use reqwest::Url;
use reqwest::header::HeaderValue;
use serde::de::DeserializeOwned;

use crate::error::{Error, Result};
use crate::http::Transport;
use crate::models::time;
use crate::models::{
    LookupResult, Manufacturer, ManufacturerCard, Medicine, MedicineCard, MedicineDetail,
    MedicineType, Meta, Page, SearchResult,
};

/// The address of the hosted API.
pub const DEFAULT_BASE_URL: &str = "https://api.oushodh.dev";

/// The environment variable the key is read from when none is passed.
pub const API_KEY_ENV: &str = "OUSHODH_API_KEY";

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_MAX_RETRIES: u32 = 2;
const FULL: Option<&str> = Some("full");

/// The parameters of List medicines. Every one is optional.
///
/// ```
/// use std::time::{Duration, SystemTime};
///
/// let params = oushodh::ListParams {
///     limit: Some(10),
///     updated_since: Some(SystemTime::now() - Duration::from_secs(3600)),
///     ..Default::default()
/// };
/// # let _ = params;
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ListParams {
    /// Medicines on one page, 1 to 10. The API's default is 10; a bigger number returns 10.
    pub limit: Option<u32>,
    /// The `next` value from the page before. Leave it out for the first page.
    pub cursor: Option<String>,
    /// Only medicines changed at or after this time, oldest change first. It is sent in UTC to
    /// the whole second, like `2026-11-08T09:30:00Z`. [`MedicineCard::last_updated_at`] reads a
    /// medicine's time in this form.
    pub updated_since: Option<SystemTime>,
    /// Only medicines whose brand, generic or manufacturer starts with these words, or whose ID
    /// matches.
    pub q: Option<String>,
    /// Only medicines with this generic, written as `generic_name` gives it; any case. The result
    /// is the medicines with this generic name.
    pub generic: Option<String>,
    /// Only medicines in this dosage form, written as `dosage_form` gives it; any case.
    pub form: Option<String>,
    /// Only medicines of this manufacturer: its `manufacturer.id`. A division's medicines count
    /// under its company.
    pub manufacturer: Option<u64>,
    /// Only medicines of this medicine system. [`MedicineType::Unknown`] is not sent.
    pub medicine_type: Option<MedicineType>,
    /// `Some(true)`: only medicines on the DGDA register. `Some(false)`: only those not on it.
    pub dgda_listed: Option<bool>,
    /// `manufacturer` gives each medicine's whole manufacturer in place of its `id` and `name`. It
    /// needs a paid plan.
    pub expand: Option<String>,
}

/// The parameters of Search medicines. Every one is optional.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchParams {
    /// Most medicines to return, 1 to 10. The API's default is 10; a bigger number returns 10.
    pub limit: Option<u32>,
    /// Skip this many of the best matches, to show the next page. The API's default is 0.
    pub offset: Option<u32>,
    /// Only medicines in this dosage form, written as `dosage_form` gives it; any case.
    pub form: Option<String>,
    /// Only medicines of this manufacturer: its `manufacturer.id`.
    pub manufacturer: Option<u64>,
    /// Only medicines of this medicine system. [`MedicineType::Unknown`] is not sent.
    pub medicine_type: Option<MedicineType>,
    /// `Some(true)`: only medicines on the DGDA register. `Some(false)`: only those not on it.
    pub dgda_listed: Option<bool>,
    /// `manufacturer` gives each medicine's whole manufacturer in place of its `id` and `name`. It
    /// needs a paid plan.
    pub expand: Option<String>,
}

/// The parameters of List manufacturers. Every one is optional.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ManufacturerParams {
    /// Manufacturers on one page, 1 to 10. The API's default is 10; a bigger number returns 10.
    pub limit: Option<u32>,
    /// The `next` value from the page before. Leave it out for the first page.
    pub cursor: Option<String>,
    /// Only manufacturers changed at or after this time, oldest change first. It is sent in UTC
    /// to the whole second.
    pub updated_since: Option<SystemTime>,
}

/// Optional parameters for an exact barcode lookup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BarcodeSearchParams {
    /// Medicines on one page, 1 to 10. The API's default is 10; a bigger number returns 10.
    pub limit: Option<u32>,
    /// Skip this many exact matches. The API's default is 0.
    pub offset: Option<u32>,
    /// Include the manufacturer object. `manufacturer` is the only value, and it needs a paid plan.
    pub expand: Option<String>,
}

/// A client for the Oushodh API.
///
/// It is cheap to clone: clones share one connection pool.
#[derive(Debug, Clone)]
pub struct Client {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    transport: Transport,
    base: Url,
}

/// Builds a [`Client`] with options. Start it with [`Client::builder`].
#[derive(Default)]
pub struct ClientBuilder {
    api_key: Option<String>,
    base_url: Option<String>,
    timeout: Option<Duration>,
    max_retries: Option<u32>,
    http: Option<reqwest::Client>,
}

impl std::fmt::Debug for ClientBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClientBuilder")
            .field("api_key", &self.api_key.as_ref().map(|_| "[redacted]"))
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("max_retries", &self.max_retries)
            .finish_non_exhaustive()
    }
}

impl ClientBuilder {
    /// The API key. Without one, [`build`](Self::build) reads `OUSHODH_API_KEY`.
    pub fn api_key(mut self, key: impl Into<String>) -> Self {
        self.api_key = Some(key.into());

        self
    }

    /// The API's address. The default is `https://api.oushodh.dev`.
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = Some(url.into());

        self
    }

    /// How long one request may take. The default is 30 seconds.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);

        self
    }

    /// How many times a request is tried again after a `429 rate_limited`, a `5xx` or a network
    /// error. The default is 2.
    pub fn max_retries(mut self, retries: u32) -> Self {
        self.max_retries = Some(retries);

        self
    }

    /// The HTTP client to send requests with, for a proxy, custom TLS or tests.
    pub fn http_client(mut self, http: reqwest::Client) -> Self {
        self.http = Some(http);

        self
    }

    /// Builds the client.
    ///
    /// Fails with [`Error::MissingKey`] when no key was passed and `OUSHODH_API_KEY` is not set.
    pub fn build(self) -> Result<Client> {
        let key = self
            .api_key
            .or_else(|| std::env::var(API_KEY_ENV).ok())
            .filter(|k| !k.trim().is_empty())
            .ok_or(Error::MissingKey)?;
        let mut key = HeaderValue::from_str(&format!("Bearer {}", key.trim()))
            .map_err(|_| Error::InvalidKey)?;

        key.set_sensitive(true);

        let raw = self
            .base_url
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
        let base = Url::parse(&raw).map_err(|_| Error::InvalidBaseUrl(raw.clone()))?;

        if base.cannot_be_a_base() || !matches!(base.scheme(), "http" | "https") {
            return Err(Error::InvalidBaseUrl(raw));
        }

        Ok(Client {
            inner: Arc::new(Inner {
                transport: Transport {
                    http: self.http.unwrap_or_default(),
                    key,
                    timeout: self.timeout.unwrap_or(DEFAULT_TIMEOUT),
                    max_retries: self.max_retries.unwrap_or(DEFAULT_MAX_RETRIES),
                },
                base,
            }),
        })
    }
}

impl Client {
    /// A client with this key and the default options.
    pub fn new(api_key: impl Into<String>) -> Result<Self> {
        Self::builder().api_key(api_key).build()
    }

    /// A client with the key in `OUSHODH_API_KEY` and the default options.
    pub fn from_env() -> Result<Self> {
        Self::builder().build()
    }

    /// A builder for a client with options.
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    /// The account the key belongs to. Use it to check that a key works.
    pub async fn meta(&self) -> Result<Meta> {
        self.get_json(self.url(&["v1", "meta"], &[])).await
    }

    /// One page of medicines as short records, in the order of their permanent number, or oldest
    /// change first with `updated_since`.
    pub async fn list_medicines(&self, params: &ListParams) -> Result<Page<MedicineCard>> {
        self.medicine_page(params, None).await
    }

    /// [`list_medicines`](Self::list_medicines) with whole records. It needs a paid plan.
    pub async fn list_medicines_full(&self, params: &ListParams) -> Result<Page<Medicine>> {
        self.medicine_page(params, FULL).await
    }

    async fn medicine_page<T: DeserializeOwned>(
        &self,
        params: &ListParams,
        view: Option<&str>,
    ) -> Result<Page<T>> {
        let limit = params.limit.map(|l| l.to_string());
        let since = params.updated_since.map(time::format);
        let manufacturer = params.manufacturer.map(|m| m.to_string());
        let dgda_listed = params.dgda_listed.map(|b| b.to_string());
        let query = [
            ("limit", limit.as_deref()),
            ("cursor", params.cursor.as_deref()),
            ("updated_since", since.as_deref()),
            ("q", params.q.as_deref()),
            ("generic", params.generic.as_deref()),
            ("form", params.form.as_deref()),
            ("manufacturer", manufacturer.as_deref()),
            (
                "type",
                params.medicine_type.and_then(MedicineType::as_query),
            ),
            ("dgda_listed", dgda_listed.as_deref()),
            ("expand", params.expand.as_deref()),
            ("view", view),
        ];

        self.get_json(self.url(&["v1", "medicines"], &query)).await
    }

    /// Every medicine that matches `params`, as short records, page after page to the end.
    ///
    /// Each page is one request. The stream ends after the first error. It is boxed, so it can be
    /// polled with `try_next` without pinning it first.
    ///
    /// ```no_run
    /// use futures_util::TryStreamExt;
    ///
    /// # async fn run() -> oushodh::Result<()> {
    /// let client = oushodh::Client::from_env()?;
    /// let all: Vec<_> = client.medicines(Default::default()).try_collect().await?;
    /// # let _ = all;
    /// # Ok(())
    /// # }
    /// ```
    pub fn medicines(&self, params: ListParams) -> BoxStream<'static, Result<MedicineCard>> {
        let client = self.clone();

        all(params.cursor.clone(), move |cursor| {
            let client = client.clone();
            let params = ListParams {
                cursor,
                ..params.clone()
            };

            async move { client.list_medicines(&params).await }
        })
    }

    /// [`medicines`](Self::medicines) with whole records. It needs a paid plan.
    pub fn medicines_full(&self, params: ListParams) -> BoxStream<'static, Result<Medicine>> {
        let client = self.clone();

        all(params.cursor.clone(), move |cursor| {
            let client = client.clone();
            let params = ListParams {
                cursor,
                ..params.clone()
            };

            async move { client.list_medicines_full(&params).await }
        })
    }

    /// Up to 10 medicines by ID in one call. A ref is an ID in any profile, an old ID or a UUID.
    ///
    /// The answer keeps the order of `refs` and leaves out the monograph. A ref that names no
    /// medicine comes back with `medicine` set to `None` and an `error`, not as an `Err`. Each
    /// ref counts as one request against the minute and the month, so a batch fits in what is
    /// left or is refused whole. With none or more than 10 refs the API answers `400`.
    pub async fn lookup_medicines<S: AsRef<str>>(&self, refs: &[S]) -> Result<LookupResult> {
        self.lookup(refs, None).await
    }

    /// [`lookup_medicines`](Self::lookup_medicines) with `expand`: `manufacturer` gives each whole
    /// manufacturer. It needs a paid plan.
    pub async fn lookup_medicines_with<S: AsRef<str>>(
        &self,
        refs: &[S],
        expand: &str,
    ) -> Result<LookupResult> {
        self.lookup(refs, Some(expand)).await
    }

    async fn lookup<S: AsRef<str>>(
        &self,
        refs: &[S],
        expand: Option<&str>,
    ) -> Result<LookupResult> {
        let refs: Vec<&str> = refs.iter().map(AsRef::as_ref).collect();
        let body = serde_json::to_vec(&serde_json::json!({ "refs": refs }))?;
        let url = self.url(&["v1", "medicines", "lookup"], &[("expand", expand)]);
        let answer = self.inner.transport.post_json(url, body).await?;

        Ok(serde_json::from_slice(&answer)?)
    }

    /// One page of manufacturers with at least one medicine, as short records in ID order, or oldest
    /// change first with `updated_since`.
    pub async fn list_manufacturers(
        &self,
        params: &ManufacturerParams,
    ) -> Result<Page<ManufacturerCard>> {
        self.manufacturer_page(params, None).await
    }

    /// [`list_manufacturers`](Self::list_manufacturers) with whole records.
    pub async fn list_manufacturers_full(
        &self,
        params: &ManufacturerParams,
    ) -> Result<Page<Manufacturer>> {
        self.manufacturer_page(params, FULL).await
    }

    async fn manufacturer_page<T: DeserializeOwned>(
        &self,
        params: &ManufacturerParams,
        view: Option<&str>,
    ) -> Result<Page<T>> {
        let limit = params.limit.map(|l| l.to_string());
        let since = params.updated_since.map(time::format);
        let query = [
            ("limit", limit.as_deref()),
            ("cursor", params.cursor.as_deref()),
            ("updated_since", since.as_deref()),
            ("view", view),
        ];

        self.get_json(self.url(&["v1", "manufacturers"], &query))
            .await
    }

    /// Every manufacturer that matches `params`, as short records, page after page to the end.
    ///
    /// Each page is one request. The stream ends after the first error.
    pub fn manufacturers(
        &self,
        params: ManufacturerParams,
    ) -> BoxStream<'static, Result<ManufacturerCard>> {
        let client = self.clone();

        all(params.cursor.clone(), move |cursor| {
            let client = client.clone();
            let params = ManufacturerParams {
                cursor,
                ..params.clone()
            };

            async move { client.list_manufacturers(&params).await }
        })
    }

    /// [`manufacturers`](Self::manufacturers) with whole records.
    pub fn manufacturers_full(
        &self,
        params: ManufacturerParams,
    ) -> BoxStream<'static, Result<Manufacturer>> {
        let client = self.clone();

        all(params.cursor.clone(), move |cursor| {
            let client = client.clone();
            let params = ManufacturerParams {
                cursor,
                ..params.clone()
            };

            async move { client.list_manufacturers_full(&params).await }
        })
    }

    /// One manufacturer by its ID, such as a medicine's `manufacturer.id`.
    pub async fn get_manufacturer(&self, id: u64) -> Result<Manufacturer> {
        let id = id.to_string();

        self.get_json(self.url(&["v1", "manufacturers", &id], &[]))
            .await
    }

    /// The best matches for a person typing, as short records, best match first. `limit` is 1 to 10;
    /// the API's default is 10.
    pub async fn search(&self, q: &str, limit: Option<u32>) -> Result<SearchResult<MedicineCard>> {
        self.search_with(
            q,
            &SearchParams {
                limit,
                ..Default::default()
            },
        )
        .await
    }

    /// [`search`](Self::search) with paging and filters. Page on by adding `limit` to `offset`.
    pub async fn search_with(
        &self,
        q: &str,
        params: &SearchParams,
    ) -> Result<SearchResult<MedicineCard>> {
        self.search_page(q, params, None).await
    }

    /// [`search_with`](Self::search_with) with whole records. It needs a paid plan.
    pub async fn search_full(
        &self,
        q: &str,
        params: &SearchParams,
    ) -> Result<SearchResult<Medicine>> {
        self.search_page(q, params, FULL).await
    }

    async fn search_page<T: DeserializeOwned>(
        &self,
        q: &str,
        params: &SearchParams,
        view: Option<&str>,
    ) -> Result<SearchResult<T>> {
        let limit = params.limit.map(|v| v.to_string());
        let offset = params.offset.map(|v| v.to_string());
        let manufacturer = params.manufacturer.map(|v| v.to_string());
        let dgda_listed = params.dgda_listed.map(|v| v.to_string());
        let query = [
            ("q", Some(q)),
            ("limit", limit.as_deref()),
            ("offset", offset.as_deref()),
            ("form", params.form.as_deref()),
            ("manufacturer", manufacturer.as_deref()),
            (
                "type",
                params.medicine_type.and_then(MedicineType::as_query),
            ),
            ("dgda_listed", dgda_listed.as_deref()),
            ("expand", params.expand.as_deref()),
            ("view", view),
        ];

        self.get_json(self.url(&["v1", "medicines", "search"], &query))
            .await
    }

    /// Find exact GTIN matches. The API validates the check digit and returns reviewed package matches only,
    /// always as whole records.
    pub async fn search_by_barcode(
        &self,
        code: &str,
        params: BarcodeSearchParams,
    ) -> Result<SearchResult<Medicine>> {
        let limit = params.limit.map(|value| value.to_string());
        let offset = params.offset.map(|value| value.to_string());
        let query = [
            ("code", Some(code)),
            ("limit", limit.as_deref()),
            ("offset", offset.as_deref()),
            ("expand", params.expand.as_deref()),
        ];

        self.get_json(self.url(&["v1", "medicines", "barcode"], &query))
            .await
    }

    /// One medicine with its medical text, by its ID in any profile, an old ID, or its UUID.
    pub async fn get_medicine(&self, id: &str) -> Result<MedicineDetail> {
        self.get_json(self.url(&["v1", "medicines", id], &[])).await
    }

    /// [`get_medicine`](Self::get_medicine) with `expand`: `manufacturer` gives the whole
    /// manufacturer. It needs a paid plan.
    pub async fn get_medicine_with(&self, id: &str, expand: &str) -> Result<MedicineDetail> {
        self.get_json(self.url(&["v1", "medicines", id], &[("expand", Some(expand))]))
            .await
    }

    /// The address of a picture, such as the file name at the end of `product_image`.
    pub fn image_url(&self, file: &str) -> String {
        self.url(&["v1", "images", file], &[]).into()
    }

    /// The bytes of a picture (JPEG, PNG or WebP). The request carries no key.
    pub async fn get_image(&self, file: &str) -> Result<Vec<u8>> {
        self.inner
            .transport
            .get(self.url(&["v1", "images", file], &[]), false)
            .await
    }

    fn url(&self, segments: &[&str], query: &[(&str, Option<&str>)]) -> Url {
        let mut url = self.inner.base.clone();

        if let Ok(mut path) = url.path_segments_mut() {
            path.pop_if_empty().extend(segments);
        }

        let pairs: Vec<_> = query
            .iter()
            .filter_map(|(k, v)| v.map(|v| (*k, v)))
            .collect();

        if !pairs.is_empty() {
            url.query_pairs_mut().extend_pairs(pairs);
        }

        url
    }

    async fn get_json<T: DeserializeOwned>(&self, url: Url) -> Result<T> {
        let body = self.inner.transport.get(url, true).await?;

        Ok(serde_json::from_slice(&body)?)
    }
}

fn all<T, F, Fut>(cursor: Option<String>, list: F) -> BoxStream<'static, Result<T>>
where
    T: Send + 'static,
    F: Fn(Option<String>) -> Fut + Send + 'static,
    Fut: Future<Output = Result<Page<T>>> + Send + 'static,
{
    stream::try_unfold(Some(cursor), move |state| {
        let page = state.map(&list);

        async move {
            let Some(page) = page else {
                return Ok::<_, Error>(None);
            };
            let page = page.await?;

            Ok(Some((page.items, page.next.map(Some))))
        }
    })
    .map_ok(|items| stream::iter(items.into_iter().map(Ok)))
    .try_flatten()
    .boxed()
}
