use serde::{Deserialize, Serialize};

use super::{Extra, Medicine};

/// The short record of a manufacturer that lists give.
/// [`Client::get_manufacturer`](crate::Client::get_manufacturer) has the rest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ManufacturerCard {
    /// The manufacturer's ID. It stays the same from one data update to the next.
    pub id: u64,
    /// The name as the DGDA register spells it.
    pub name: String,
    /// The register that lists it, such as `allopathic` or `herbal`.
    pub medicine_type: Option<String>,
    /// How many medicines it makes, divisions included.
    pub medicines: u64,
    /// When this record last changed, such as `2026-11-09T15:27:34Z`.
    pub updated_at: String,
    /// Every other field the API sent.
    #[serde(flatten)]
    pub extra: Extra,
}

impl ManufacturerCard {
    /// `updated_at` as a time, to pass back as `updated_since`. `None` if the API ever sends it in
    /// another form.
    pub fn updated_at_time(&self) -> Option<std::time::SystemTime> {
        super::time::parse(&self.updated_at)
    }
}

/// The whole record of a manufacturer.
///
/// On a medicine the API sends only `id` and `name` unless the request asks for
/// `expand=manufacturer`: every other field is then `None`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Manufacturer {
    /// The manufacturer's ID. It stays the same from one data update to the next.
    pub id: u64,
    /// The name as the DGDA register spells it.
    pub name: String,
    /// Divisions and other spellings linked to this company.
    pub names: Option<Vec<ManufacturerName>>,
    /// `true` when the DGDA company list names it.
    pub dgda_listed: Option<bool>,
    /// The address the DGDA company list gives.
    pub address: Option<String>,
    /// The licence number, from the DGDA list; traditional registers give one.
    pub licence: Option<String>,
    /// The licence number for biological products, from the DGDA list.
    pub licence_bio: Option<String>,
    /// The licence number for other products, from the DGDA list.
    pub licence_non_bio: Option<String>,
    /// Until when the licence is valid, as the DGDA list writes it.
    pub licence_valid_until: Option<String>,
    /// The status the DGDA list gives.
    pub dgda_status: Option<String>,
    /// The register that lists it, such as `allopathic` or `herbal`.
    pub medicine_type: Option<String>,
    /// The manufacturer's own website.
    pub website: Option<String>,
    /// A short profile in plain words, or `None` when there is none yet.
    pub about: Option<ManufacturerAbout>,
    /// How many medicines it makes, divisions included.
    pub medicines: Option<u64>,
    /// When this record last changed, such as `2026-11-09T15:27:34Z`.
    pub updated_at: Option<String>,
    /// Fields this version does not know.
    #[serde(flatten)]
    pub extra: Extra,
}

impl Manufacturer {
    /// `updated_at` as a time, to pass back as `updated_since`. `None` if the API ever sends it in
    /// another form.
    pub fn updated_at_time(&self) -> Option<std::time::SystemTime> {
        super::time::parse(self.updated_at.as_deref()?)
    }
}

/// A division or another spelling linked to a manufacturer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ManufacturerName {
    /// The name.
    pub name: String,
    /// `division` for a division or unit, `name` for another spelling.
    pub role: String,
}

/// A manufacturer's short profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ManufacturerAbout {
    /// The profile, one paragraph each.
    pub paragraphs: Vec<String>,
    /// `false` while no person has checked the text. A model writes it from the manufacturer's
    /// public pages.
    pub reviewed: bool,
}

/// The answer of Look up many medicines: one item per ref, in the order sent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct LookupResult {
    /// One entry per ref sent.
    pub items: Vec<LookupItem>,
    /// Fields this version does not know.
    #[serde(flatten)]
    pub extra: Extra,
}

/// The answer for one ref of Look up many medicines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct LookupItem {
    /// The ref as sent.
    pub r#ref: String,
    /// The medicine, or `None` when the ref names none. The monograph is left out.
    pub medicine: Option<Medicine>,
    /// Only when `medicine` is `None`: why.
    #[serde(default)]
    pub error: Option<LookupError>,
    /// Fields this version does not know.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Why a ref of Look up many medicines has no medicine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct LookupError {
    /// `not_found`: no medicine has this ID. `ambiguous`: a display ID in more than one profile;
    /// send the UUID.
    pub code: LookupErrorCode,
    /// For people. Do not match on it; it may change.
    pub message: String,
}

/// The `code` of a [`LookupError`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum LookupErrorCode {
    /// No medicine has this ID.
    NotFound,
    /// A display ID in more than one profile; send the UUID.
    Ambiguous,
    /// A code this version does not know.
    #[serde(other)]
    Unknown,
}
