//! Every government office, with its website, phones, emails and the people
//! it names for the public to reach: `data/config/offices.json`.
//!
//! The data is GovTech Nepal's Government Directory, read from the offices'
//! own sites and used with its author's permission. `sajilo-config-publish
//! offices` rebuilds the file from theirs. Officers and numbers change often,
//! so it is a pack of its own: a correction reaches people without a release,
//! and without re-sending the small `directory` pack.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::check::{email, https_url, optional_text, text, web_url};
use super::{Pack, Slot};

const MAX_OFFICES: usize = 3000;
const MAX_NAME: usize = 160;
const MAX_TEXT: usize = 240;
/// Phones, emails or people on one office.
const MAX_LINES: usize = 40;

macro_rules! dto {
    ($($(#[$meta:meta])* pub struct $name:ident { $($body:tt)* })+) => {$(
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase")]
        #[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export, export_to = "api/"))]
        pub struct $name { $($body)* }
    )+};
}

macro_rules! dto_enum {
    ($(#[$meta:meta])* pub enum $name:ident { $($(#[$doc:meta])* $variant:ident),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase")]
        #[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export, export_to = "api/"))]
        pub enum $name { $($(#[$doc])* $variant),+ }
    };
}

dto_enum! {
    /// What an office is. The app's lists are made of these.
    pub enum OfficeKind {
        HeadOfState,
        PrimeMinister,
        Parliament,
        Judiciary,
        Ministry,
        /// A department, centre or company a ministry lists; see `under`.
        Department,
        Mission,
        ConstitutionalBody,
        Commission,
        Authority,
        Service,
        Fund,
        Company,
        Regulator,
        ProvinceHead,
        ChiefMinister,
        ProvincialAssembly,
        ProvincialServiceCommission,
        ProvincialMinistry,
        DistrictAdministration,
        DistrictCoordination,
        AreaAdministration,
        BorderAdministration,
        MetropolitanCity,
        SubMetropolitanCity,
        Municipality,
        RuralMunicipality,
    }
}

impl OfficeKind {
    /// Belongs to one province.
    pub const fn is_provincial(self) -> bool {
        matches!(
            self,
            Self::ProvinceHead
                | Self::ChiefMinister
                | Self::ProvincialAssembly
                | Self::ProvincialServiceCommission
                | Self::ProvincialMinistry
        )
    }

    /// Belongs to one district: its offices and its local levels.
    pub const fn is_local(self) -> bool {
        matches!(
            self,
            Self::DistrictAdministration
                | Self::DistrictCoordination
                | Self::AreaAdministration
                | Self::BorderAdministration
                | Self::MetropolitanCity
                | Self::SubMetropolitanCity
                | Self::Municipality
                | Self::RuralMunicipality
        )
    }
}

dto_enum! {
    /// How sure an entry is.
    pub enum OfficeStatus {
        /// Copied from the office's own site.
        Live,
        /// From another official page's list of offices.
        Listed,
        /// The site did not open; no contact is given.
        Unconfirmed,
    }
}

dto_enum! {
    pub enum OfficeRole {
        Head,
        Spokesperson,
        AssistantSpokesperson,
        InformationOfficer,
        GrievanceOfficer,
        Other,
    }
}

dto_enum! {
    pub enum SocialNetwork { Facebook, X, Youtube, Instagram, Tiktok, Linkedin }
}

impl SocialNetwork {
    /// The one site its pages live on.
    #[must_use]
    pub const fn host(self) -> &'static str {
        match self {
            Self::Facebook => "facebook.com",
            Self::X => "x.com",
            Self::Youtube => "youtube.com",
            Self::Instagram => "instagram.com",
            Self::Tiktok => "tiktok.com",
            Self::Linkedin => "linkedin.com",
        }
    }
}

dto! {
    pub struct OfficePhone {
        /// What the office calls the line, in its own words.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub label: Option<String>,
        /// As the office writes it, in 0-9.
        pub number: String,
        /// What to dial. Missing when the written form is not one whole
        /// number: an extension, or a line without its area code.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub tel: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[cfg_attr(feature = "typescript", ts(optional, as = "Option<bool>"))]
        pub toll_free: bool,
    }

    /// Someone the office names for the public: an information officer, a
    /// spokesperson, whoever hears complaints.
    pub struct OfficePerson {
        pub name: String,
        pub roles: Vec<OfficeRole>,
        /// The post as the office writes it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub post: Option<String>,
        /// Their rank, when the site gives one besides the post.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub title: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "typescript", ts(optional, as = "Option<Vec<OfficePhone>>"))]
        pub phones: Vec<OfficePhone>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub email: Option<String>,
    }

    pub struct OfficeEmail {
        pub address: String,
        /// What the office uses it for, in its own words.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub label: Option<String>,
    }

    /// Where an office takes complaints, besides an officer it names for them.
    pub struct OfficeComplaints {
        /// The page to file one on.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub url: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "typescript", ts(optional, as = "Option<Vec<OfficePhone>>"))]
        pub phones: Vec<OfficePhone>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "typescript", ts(optional, as = "Option<Vec<String>>"))]
        pub emails: Vec<String>,
    }

    /// One of an office's own pages on a social network.
    pub struct OfficeSocial {
        pub network: SocialNetwork,
        pub url: String,
    }

    pub struct Office {
        pub id: String,
        pub kind: OfficeKind,
        pub name: String,
        pub name_ne: String,
        /// The office that lists this one, usually its ministry.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub under: Option<String>,
        /// English names, spelled as in `data/places/nepal.json`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub province: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub district: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub website: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub address: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "typescript", ts(optional, as = "Option<Vec<OfficePhone>>"))]
        pub phones: Vec<OfficePhone>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub whatsapp: Option<OfficePhone>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub viber: Option<OfficePhone>,
        /// As the office writes them, in 0-9.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "typescript", ts(optional, as = "Option<Vec<String>>"))]
        pub fax: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "typescript", ts(optional, as = "Option<Vec<OfficeEmail>>"))]
        pub emails: Vec<OfficeEmail>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "typescript", ts(optional, as = "Option<Vec<OfficePerson>>"))]
        pub people: Vec<OfficePerson>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub complaints: Option<OfficeComplaints>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(feature = "typescript", ts(optional, as = "Option<Vec<OfficeSocial>>"))]
        pub social: Vec<OfficeSocial>,
        /// Other words people search it by, in either script.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub keywords: Option<String>,
        pub status: OfficeStatus,
        /// The page the contacts were read from, when it isn't the office's own
        /// site.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "typescript", ts(optional))]
        pub source: Option<String>,
    }

    pub struct OfficesPack {
        /// The day the offices' sites were read, `YYYY-MM-DD`.
        pub read_on: String,
        pub offices: Vec<Office>,
    }
}

fn phone(field: &str, phone: &OfficePhone) -> Result<(), String> {
    text(&format!("{field}.number"), &phone.number, MAX_TEXT)?;
    if let Some(label) = &phone.label {
        text(&format!("{field}.label"), label, MAX_TEXT)?;
    }
    if let Some(tel) = &phone.tel {
        let digits = tel.strip_prefix('+').unwrap_or(tel);
        if !(3..=15).contains(&digits.len()) || !digits.chars().all(|c| c.is_ascii_digit()) {
            return Err(format!("{field}.tel is not a phone number"));
        }
    }
    Ok(())
}

fn complaints(field: &str, to: &OfficeComplaints) -> Result<(), String> {
    if let Some(url) = &to.url {
        web_url(&format!("{field}.url"), url)?;
    }
    if to.phones.len() > MAX_LINES || to.emails.len() > MAX_LINES {
        return Err(format!("{field} has more than {MAX_LINES} of one contact"));
    }
    for (i, line) in to.phones.iter().enumerate() {
        phone(&format!("{field}.phones[{i}]"), line)?;
    }
    for (i, address) in to.emails.iter().enumerate() {
        email(&format!("{field}.emails[{i}]"), address)?;
    }
    Ok(())
}

/// A page on the network it is shown as, never a link to somewhere else.
fn social(field: &str, page: &OfficeSocial) -> Result<(), String> {
    https_url(field, &page.url)?;
    let host = page.url["https://".len()..]
        .split(['/', '?', '#', ':'])
        .next()
        .unwrap_or_default();
    let home = page.network.host();
    if host != home && !host.ends_with(&format!(".{home}")) {
        return Err(format!("{field} is not on {home}"));
    }
    Ok(())
}

fn office(field: &str, office: &Office) -> Result<(), String> {
    text(&format!("{field}.name"), &office.name, MAX_NAME)?;
    text(&format!("{field}.nameNe"), &office.name_ne, MAX_NAME)?;
    for (name, value) in [
        ("province", &office.province),
        ("district", &office.district),
        ("address", &office.address),
        ("keywords", &office.keywords),
    ] {
        if let Some(value) = value {
            optional_text(&format!("{field}.{name}"), value, MAX_TEXT)?;
        }
    }
    for (name, value) in [("website", &office.website), ("source", &office.source)] {
        if let Some(value) = value {
            web_url(&format!("{field}.{name}"), value)?;
        }
    }
    if office.kind.is_local() && office.district.is_none() {
        return Err(format!("{field} is a district's office without a district"));
    }
    if office.kind.is_provincial() && office.province.is_none() {
        return Err(format!("{field} is a provincial office without a province"));
    }
    let lines = [
        office.phones.len(),
        office.fax.len(),
        office.emails.len(),
        office.people.len(),
        office.social.len(),
    ];
    if lines.into_iter().any(|count| count > MAX_LINES) {
        return Err(format!("{field} has more than {MAX_LINES} of one contact"));
    }
    for (i, line) in office.phones.iter().enumerate() {
        phone(&format!("{field}.phones[{i}]"), line)?;
    }
    for (name, line) in [("whatsapp", &office.whatsapp), ("viber", &office.viber)] {
        if let Some(line) = line {
            phone(&format!("{field}.{name}"), line)?;
        }
    }
    for (i, number) in office.fax.iter().enumerate() {
        text(&format!("{field}.fax[{i}]"), number, MAX_TEXT)?;
    }
    for (i, line) in office.emails.iter().enumerate() {
        email(&format!("{field}.emails[{i}]"), &line.address)?;
        if let Some(label) = &line.label {
            text(&format!("{field}.emails[{i}].label"), label, MAX_TEXT)?;
        }
    }
    if let Some(to) = &office.complaints {
        complaints(&format!("{field}.complaints"), to)?;
    }
    for (i, page) in office.social.iter().enumerate() {
        social(&format!("{field}.social[{i}]"), page)?;
    }
    for (i, person) in office.people.iter().enumerate() {
        let field = format!("{field}.people[{i}]");
        text(&format!("{field}.name"), &person.name, MAX_NAME)?;
        if person.roles.is_empty() || person.phones.len() > MAX_LINES {
            return Err(format!("{field} has no role, or too many phones"));
        }
        if let Some(post) = &person.post {
            text(&format!("{field}.post"), post, MAX_TEXT)?;
        }
        if let Some(title) = &person.title {
            text(&format!("{field}.title"), title, MAX_TEXT)?;
        }
        for (j, line) in person.phones.iter().enumerate() {
            phone(&format!("{field}.phones[{j}]"), line)?;
        }
        if let Some(address) = &person.email {
            email(&format!("{field}.email"), address)?;
        }
    }
    Ok(())
}

impl Pack for OfficesPack {
    const NAME: &'static str = "offices";
    const SCHEMA: u32 = 1;

    fn bundled_json() -> &'static str {
        include_str!("../../../../data/config/offices.json")
    }

    fn validate(&self) -> Result<(), String> {
        if self.read_on.parse::<chrono::NaiveDate>().is_err() {
            return Err("readOn is not a date".to_owned());
        }
        if self.offices.is_empty() || self.offices.len() > MAX_OFFICES {
            return Err(format!("offices must number 1 to {MAX_OFFICES}"));
        }
        let mut ids = BTreeSet::new();
        for entry in &self.offices {
            let slug = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
            if entry.id.is_empty() || entry.id.len() > 60 || !entry.id.chars().all(slug) {
                return Err(format!("office id {:?} is not a slug", entry.id));
            }
            if !ids.insert(entry.id.as_str()) {
                return Err(format!("office id {} is used twice", entry.id));
            }
            office(&entry.id, entry)?;
        }
        for entry in &self.offices {
            if let Some(under) = &entry.under
                && !ids.contains(under.as_str())
            {
                return Err(format!("{}.under names no office", entry.id));
            }
        }
        Ok(())
    }

    fn slot() -> &'static Slot<Self> {
        static SLOT: Slot<OfficesPack> = Slot::new();
        &SLOT
    }
}
