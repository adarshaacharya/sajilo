//! Phone numbers, official sites and keeper templates:
//! `data/config/directory.json`.
//!
//! Numbers change, portals move, and fees and checklists change every
//! fiscal year. Kept as a pack so a stale number is fixed the day it is
//! reported.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::check::{https_url, optional_text, text};
use super::{Pack, Slot};

const MAX_ENTRIES: usize = 200;
const MAX_LABEL: usize = 120;
const MAX_NOTE: usize = 400;
const MAX_NEEDS: usize = 200;
const MAX_PHRASES: usize = 60;
const MAX_TARGETS: usize = 8;

macro_rules! dto_enum {
    ($(#[$meta:meta])* pub enum $name:ident { $($variant:ident),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase")]
        #[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export, export_to = "api/"))]
        pub enum $name { $($variant),+ }
    };
}

dto_enum! { pub enum ContactCategory { Emergency, Government, Utility, Health } }
dto_enum! { pub enum ContactTone { Urgent, Support } }
dto_enum! { pub enum WebsiteType { Checker, Portal, App } }
dto_enum! {
    /// Stored on reminders for filtering and backups.
    pub enum TemplateCategory { Identity, Vehicle, Home, Money, Health, Application }
}
dto_enum! {
    /// An office everyone has their own of, found by the place named in the
    /// search or, with none named, by the reader's district.
    pub enum LocalOffice { DistrictOffice, Municipality }
}
dto_enum! { pub enum TemplateRecurrence { None, Monthly, MonthlyBs, YearlyAd, YearlyBs } }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub struct Contact {
    pub name: String,
    pub name_ne: String,
    pub number: String,
    pub description: String,
    pub description_ne: String,
    pub category: ContactCategory,
    pub tone: ContactTone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub struct Website {
    pub name: String,
    pub name_ne: String,
    pub description: String,
    pub description_ne: String,
    #[serde(rename = "type")]
    #[cfg_attr(feature = "typescript", ts(rename = "type"))]
    pub kind: WebsiteType,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub struct ReminderTemplate {
    pub id: String,
    pub title: String,
    pub category: TemplateCategory,
    /// What to have ready, where to pay, what lateness costs.
    pub tips: Vec<String>,
    /// Empty when there is no one official site (an internet bill).
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub recurrence: Option<TemplateRecurrence>,
    pub remind_days: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub struct RenewalGuide {
    pub url: String,
    pub fee: String,
    pub location: String,
    pub checklist: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub note: Option<String>,
}

/// The document kinds a renewal guide can be for: the ones that renew.
pub const RENEWABLE_DOCUMENTS: [&str; 5] = [
    "passport",
    "drivingLicence",
    "bluebook",
    "insurance",
    "warranty",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub struct DirectoryNeed {
    pub id: String,
    pub title: String,
    pub title_ne: String,
    /// How people say it, in English, Nepali and romanised Nepali. A phrase
    /// counts when every word of it is in the search.
    pub phrases: Vec<String>,
    /// `number`s of the pack's own contacts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "typescript", ts(optional, as = "Option<Vec<String>>"))]
    pub numbers: Vec<String>,
    /// `url`s of the pack's own websites.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "typescript", ts(optional, as = "Option<Vec<String>>"))]
    pub websites: Vec<String>,
    /// `id`s in the `offices` pack. One it doesn't have is left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "typescript", ts(optional, as = "Option<Vec<String>>"))]
    pub offices: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub local: Option<LocalOffice>,
}

/// Everything the Directory and the renewal reminders are drawn from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, export_to = "api/")
)]
pub struct DirectoryPack {
    pub contacts: Vec<Contact>,
    pub websites: Vec<Website>,
    pub reminder_templates: Vec<ReminderTemplate>,
    pub renewal_guides: BTreeMap<String, RenewalGuide>,
    /// What people come for, in their own words, and where each is handled.
    #[serde(default)]
    pub needs: Vec<DirectoryNeed>,
}

/// An official link: empty, or a public https URL.
fn link(field: &str, url: &str) -> Result<(), String> {
    if url.is_empty() {
        Ok(())
    } else {
        https_url(field, url)
    }
}

impl DirectoryPack {
    /// A need must lead somewhere this pack really has, or a search would
    /// answer with a heading and nothing under it.
    fn check_needs(&self) -> Result<(), String> {
        if self.needs.len() > MAX_NEEDS {
            return Err(format!("more than {MAX_NEEDS} needs"));
        }
        let numbers: BTreeSet<_> = self.contacts.iter().map(|c| c.number.as_str()).collect();
        let urls: BTreeSet<_> = self.websites.iter().map(|w| w.url.as_str()).collect();
        let mut ids = BTreeSet::new();
        for (i, need) in self.needs.iter().enumerate() {
            let field = format!("needs[{i}]");
            text(&format!("{field}.id"), &need.id, 40)?;
            if !ids.insert(need.id.as_str()) {
                return Err(format!("{field}.id is used twice"));
            }
            text(&format!("{field}.title"), &need.title, MAX_LABEL)?;
            text(&format!("{field}.titleNe"), &need.title_ne, MAX_LABEL)?;
            if need.phrases.is_empty() || need.phrases.len() > MAX_PHRASES {
                return Err(format!("{field} needs 1 to {MAX_PHRASES} phrases"));
            }
            for (j, phrase) in need.phrases.iter().enumerate() {
                text(&format!("{field}.phrases[{j}]"), phrase, 60)?;
            }
            if let Some(number) = need.numbers.iter().find(|n| !numbers.contains(n.as_str())) {
                return Err(format!("{field}: no contact has the number {number}"));
            }
            if let Some(url) = need.websites.iter().find(|u| !urls.contains(u.as_str())) {
                return Err(format!("{field}: no website has the url {url}"));
            }
            for (j, office) in need.offices.iter().enumerate() {
                text(&format!("{field}.offices[{j}]"), office, 60)?;
            }
            let targets = need.numbers.len() + need.websites.len() + need.offices.len();
            if targets > MAX_TARGETS || (targets == 0 && need.local.is_none()) {
                return Err(format!("{field} must lead to 1 to {MAX_TARGETS} places"));
            }
        }
        Ok(())
    }
}

impl Pack for DirectoryPack {
    const NAME: &'static str = "directory";
    const SCHEMA: u32 = 1;

    fn bundled_json() -> &'static str {
        include_str!("../../../../data/config/directory.json")
    }

    fn validate(&self) -> Result<(), String> {
        if self.contacts.is_empty() || self.websites.is_empty() {
            return Err("contacts and websites must not be empty".to_owned());
        }
        if self.contacts.len() + self.websites.len() + self.reminder_templates.len() > MAX_ENTRIES {
            return Err(format!("more than {MAX_ENTRIES} entries"));
        }
        for (i, contact) in self.contacts.iter().enumerate() {
            let field = format!("contacts[{i}]");
            text(&format!("{field}.name"), &contact.name, MAX_LABEL)?;
            text(&format!("{field}.nameNe"), &contact.name_ne, MAX_LABEL)?;
            text(
                &format!("{field}.description"),
                &contact.description,
                MAX_LABEL,
            )?;
            text(
                &format!("{field}.descriptionNe"),
                &contact.description_ne,
                MAX_LABEL,
            )?;
            let number = &contact.number;
            if number.is_empty()
                || number.len() > 20
                || !number
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == '-' || c == '+')
            {
                return Err(format!("{field}.number is not a phone number"));
            }
        }
        for (i, site) in self.websites.iter().enumerate() {
            let field = format!("websites[{i}]");
            text(&format!("{field}.name"), &site.name, MAX_LABEL)?;
            text(&format!("{field}.nameNe"), &site.name_ne, MAX_LABEL)?;
            text(
                &format!("{field}.description"),
                &site.description,
                MAX_LABEL,
            )?;
            text(
                &format!("{field}.descriptionNe"),
                &site.description_ne,
                MAX_LABEL,
            )?;
            https_url(&format!("{field}.url"), &site.url)?;
        }
        let mut ids = BTreeSet::new();
        for (i, template) in self.reminder_templates.iter().enumerate() {
            let field = format!("reminderTemplates[{i}]");
            // Reminders store the id they were started from; it must stay a slug.
            if template.id.is_empty()
                || template.id.len() > 40
                || !template
                    .id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-')
                || !ids.insert(template.id.as_str())
            {
                return Err(format!("{field}.id is not a unique slug"));
            }
            text(&format!("{field}.title"), &template.title, MAX_LABEL)?;
            link(&format!("{field}.url"), &template.url)?;
            if template.tips.len() > 12 {
                return Err(format!("{field} has more than 12 tips"));
            }
            for (j, tip) in template.tips.iter().enumerate() {
                text(&format!("{field}.tips[{j}]"), tip, MAX_LABEL)?;
            }
            if template.remind_days.len() > 6 || template.remind_days.iter().any(|d| *d > 90) {
                return Err(format!("{field}.remindDays is out of range"));
            }
        }
        for (kind, guide) in &self.renewal_guides {
            let field = format!("renewalGuides.{kind}");
            if !RENEWABLE_DOCUMENTS.contains(&kind.as_str()) {
                return Err(format!("{field} is not a renewable document"));
            }
            link(&format!("{field}.url"), &guide.url)?;
            optional_text(&format!("{field}.fee"), &guide.fee, MAX_LABEL)?;
            text(&format!("{field}.location"), &guide.location, MAX_LABEL)?;
            for (j, item) in guide.checklist.iter().enumerate() {
                text(&format!("{field}.checklist[{j}]"), item, MAX_LABEL)?;
            }
            if let Some(note) = &guide.note {
                optional_text(&format!("{field}.note"), note, MAX_NOTE)?;
            }
        }
        self.check_needs()
    }

    fn slot() -> &'static Slot<Self> {
        static SLOT: Slot<DirectoryPack> = Slot::new();
        &SLOT
    }
}
