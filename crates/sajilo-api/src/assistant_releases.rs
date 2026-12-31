//! Which files the assistant's parts are made of, and where to get them:
//! `data/config/assistant.json`.
//!
//! The parts are far too large for Sajilo's installer, and a better model
//! shouldn't need a new Sajilo. So this pack says which release of each part
//! to use. It is signed like every other pack and names each file by its
//! SHA-256, so it doesn't matter who hosts the files.
//!
//! A release is a set of files, not one: most of a model is the same from one
//! release to the next, and a file that is already on the computer is not
//! downloaded again.

use sajilo_core::config::check::{https_url, text};
use sajilo_core::config::{Pack, Slot};
use serde::{Deserialize, Serialize};

use crate::announcement::parse_version;
use crate::assistant::AssistantPart;

const MAX_RELEASES: usize = 8;
const MAX_VERSION: usize = 20;
const MAX_URLS: usize = 4;
/// Far above any part there is; it keeps a mistake from filling a disk.
const MAX_FILE: u64 = 4 * 1024 * 1024 * 1024;
/// Instructions and a list of actions are read whole.
pub const MAX_WORDS: u64 = 256 * 1024;

/// What a file of a release is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileRole {
    /// The model itself. Every release has one.
    Model,
    /// What our training changed in it, kept apart so that a new training is
    /// a small download.
    Trained,
    /// Goes in the place of `Trained` for one other job: writing the English
    /// words of what was heard in English letters.
    Letters,
    /// The instructions and actions this model was trained with. Without it,
    /// the ones built into Sajilo are used.
    Words,
    /// Names the listening model may hear.
    Names,
    /// What the voice needs to know about its model.
    Settings,
    /// The licences and notices of the other files, as text: whoever gets
    /// those gets this. Sajilo itself never reads it.
    Notices,
    /// From a later Sajilo. This one leaves such a release alone.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseFile {
    pub role: FileRole,
    /// Lowercase hex. Also its name on the user's disk.
    pub sha256: String,
    pub size: u64,
    /// The same file in several places, the first tried first.
    pub urls: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    /// What people see, such as `1.1`. Nothing is worked out from it.
    pub version: String,
    /// The oldest Sajilo that can use it, inclusive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_app: Option<String>,
    /// For the listening model: how sure it has to be of a word, from 0 to 1,
    /// before that is written in English letters. Measured for each model;
    /// without it, [`sajilo_core::letters::HEARD`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sure_from: Option<f64>,
    pub files: Vec<ReleaseFile>,
}

impl Release {
    pub fn file(&self, role: FileRole) -> Option<&ReleaseFile> {
        self.files.iter().find(|file| file.role == role)
    }

    pub fn size(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    /// Whether it is made of the same files, wherever they come from.
    pub fn is_same(&self, other: &Self) -> bool {
        self.files.len() == other.files.len()
            && self.files.iter().all(|file| {
                other
                    .file(file.role)
                    .is_some_and(|same| same.sha256 == file.sha256)
            })
    }

    fn suits(&self, app: (u64, u64, u64)) -> bool {
        self.file(FileRole::Unknown).is_none()
            && self
                .min_app
                .as_deref()
                .is_none_or(|min| parse_version(min).is_some_and(|min| app >= min))
    }

    fn check(&self, field: &str) -> Result<(), String> {
        text(&format!("{field}.version"), &self.version, MAX_VERSION)?;
        if let Some(min) = &self.min_app
            && parse_version(min).is_none()
        {
            return Err(format!("{field}.minApp is not a version"));
        }
        // Less sure than that is a guess.
        if self
            .sure_from
            .is_some_and(|sure| !(0.5..=1.0).contains(&sure))
        {
            return Err(format!("{field}.sureFrom is not between 0.5 and 1"));
        }
        if self.file(FileRole::Model).is_none() {
            return Err(format!("{field} has no model"));
        }
        // It would be put on top of what is already in the model.
        if self.file(FileRole::Letters).is_some() && self.file(FileRole::Trained).is_none() {
            return Err(format!("{field} has letters and nothing trained"));
        }
        for (index, file) in self.files.iter().enumerate() {
            let field = format!("{field}.files[{index}]");
            // Of the unknown ones there may be several, all from later on.
            let twice = file.role != FileRole::Unknown
                && self.files[..index].iter().any(|one| one.role == file.role);
            if twice {
                return Err(format!("{field} has the role of one before it"));
            }
            let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
            if file.sha256.len() != 64 || !file.sha256.chars().all(hex) {
                return Err(format!("{field}.sha256 is not lowercase SHA-256"));
            }
            let most = match file.role {
                FileRole::Words => MAX_WORDS,
                _ => MAX_FILE,
            };
            if file.size == 0 || file.size > most {
                return Err(format!("{field}.size is not between 1 and {most}"));
            }
            if file.urls.is_empty() || file.urls.len() > MAX_URLS {
                return Err(format!("{field} needs 1 to {MAX_URLS} urls"));
            }
            for url in &file.urls {
                https_url(&format!("{field}.urls"), url)?;
            }
        }
        Ok(())
    }
}

/// The releases of each part, the one to use first. After it come older ones,
/// for a Sajilo that is too old for the first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AssistantPack {
    pub understands: Vec<Release>,
    pub hears: Vec<Release>,
    pub man_voice: Vec<Release>,
    pub woman_voice: Vec<Release>,
}

impl AssistantPack {
    fn releases(&self, part: AssistantPart) -> &[Release] {
        match part {
            AssistantPart::Understands => &self.understands,
            AssistantPart::Hears => &self.hears,
            AssistantPart::ManVoice => &self.man_voice,
            AssistantPart::WomanVoice => &self.woman_voice,
        }
    }

    /// The release of `part` this Sajilo should have. The order decides, not
    /// the version: to go back to an earlier one, it is put first again.
    pub fn release(&self, part: AssistantPart, app_version: &str) -> Option<&Release> {
        let app = parse_version(app_version)?;
        self.releases(part).iter().find(|one| one.suits(app))
    }
}

impl Pack for AssistantPack {
    const NAME: &'static str = "assistant";
    const SCHEMA: u32 = 1;

    fn bundled_json() -> &'static str {
        include_str!("../../../data/config/assistant.json")
    }

    fn validate(&self) -> Result<(), String> {
        for (name, releases) in [
            ("understands", &self.understands),
            ("hears", &self.hears),
            ("manVoice", &self.man_voice),
            ("womanVoice", &self.woman_voice),
        ] {
            if releases.len() > MAX_RELEASES {
                return Err(format!("{name} has more than {MAX_RELEASES} releases"));
            }
            for (index, release) in releases.iter().enumerate() {
                release.check(&format!("{name}[{index}]"))?;
            }
        }
        Ok(())
    }

    fn slot() -> &'static Slot<Self> {
        static SLOT: Slot<AssistantPack> = Slot::new();
        &SLOT
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn file(role: &str, mark: char) -> Value {
        json!({
            "role": role,
            "sha256": mark.to_string().repeat(64),
            "size": 5,
            "urls": ["https://example.com/file"],
        })
    }

    fn pack(releases: Value) -> Result<AssistantPack, String> {
        AssistantPack::parse(&json!({ "understands": releases }).to_string())
            .map_err(|error| error.to_string())
    }

    fn version(pack: &AssistantPack, app: &str) -> Option<String> {
        pack.release(AssistantPart::Understands, app)
            .map(|release| release.version.clone())
    }

    #[test]
    fn an_older_sajilo_keeps_the_release_made_for_it() {
        let pack = pack(json!([
            { "version": "2.0", "minApp": "0.2.0", "files": [file("model", 'b')] },
            { "version": "1.0", "files": [file("model", 'a')] },
        ]))
        .unwrap();
        assert_eq!(version(&pack, "0.2.0").as_deref(), Some("2.0"));
        assert_eq!(version(&pack, "0.1.60").as_deref(), Some("1.0"));
        assert_eq!(version(&pack, "not a version"), None);
        assert!(pack.release(AssistantPart::Hears, "0.2.0").is_none());
    }

    #[test]
    fn the_order_decides_so_that_a_release_can_be_taken_back() {
        let pack = pack(json!([
            { "version": "1.0", "files": [file("model", 'a')] },
            { "version": "1.1", "files": [file("model", 'b')] },
        ]))
        .unwrap();
        assert_eq!(version(&pack, "0.2.0").as_deref(), Some("1.0"));
    }

    #[test]
    fn the_notices_of_a_release_come_with_it() {
        let files = json!([file("model", 'a'), file("notices", 'b')]);
        let pack = pack(json!([{ "version": "1.0", "files": files }])).unwrap();
        let release = pack.release(AssistantPart::Understands, "0.2.0").unwrap();
        assert!(release.file(FileRole::Notices).is_some());
    }

    #[test]
    fn a_kind_of_file_from_later_on_is_left_alone() {
        let pack = pack(json!([
            { "version": "3.0", "files": [file("model", 'c'), file("pictures", 'd')] },
            { "version": "1.0", "files": [file("model", 'a')] },
        ]))
        .unwrap();
        assert_eq!(version(&pack, "9.0.0").as_deref(), Some("1.0"));
    }

    #[test]
    fn the_same_files_elsewhere_are_the_same_release() {
        let read = |value: Value| serde_json::from_value::<Release>(value).unwrap();
        let one =
            read(json!({ "version": "1.0", "files": [file("model", 'a'), file("trained", 'b')] }));
        let mut other = one.clone();
        other.version = "1.0.1".to_owned();
        other.files[0].urls = vec!["https://example.org/other".to_owned()];
        assert!(one.is_same(&other));
        other.files[1].sha256 = "c".repeat(64);
        assert!(!one.is_same(&other));
        other.files.pop();
        assert!(!one.is_same(&other));
    }

    #[test]
    fn a_signed_pack_still_has_bounds() {
        let with = |change: &dyn Fn(&mut Value)| {
            let mut release = json!({ "version": "1.0", "files": [file("model", 'a')] });
            change(&mut release);
            pack(json!([release]))
        };
        assert!(with(&|_| {}).is_ok());
        for (change, said) in [
            (json!("http://example.com/file"), "https"),
            (json!("https://127.0.0.1/file"), "public host"),
        ] {
            let refused = with(&|release| release["files"][0]["urls"][0] = change.clone());
            assert!(refused.unwrap_err().contains(said));
        }
        assert!(with(&|release| release["files"][0]["urls"] = json!([])).is_err());
        assert!(with(&|release| release["files"][0]["size"] = json!(0)).is_err());
        assert!(with(&|release| release["files"][0]["size"] = json!(9_000_000_000_u64)).is_err());
        assert!(with(&|release| release["files"][0]["sha256"] = json!("../../x")).is_err());
        assert!(with(&|release| release["files"][0]["role"] = json!("trained")).is_err());
        assert!(with(&|release| release["minApp"] = json!("soon")).is_err());
        assert!(with(&|release| release["version"] = json!("")).is_err());
        assert!(with(&|release| release["sureFrom"] = json!(0.9)).is_ok());
        assert!(with(&|release| release["sureFrom"] = json!(90)).is_err());
        let letters = |first: &str| {
            let files = [file("model", 'a'), file(first, 'b'), file("letters", 'c')];
            pack(json!([{ "version": "1", "files": files }]))
        };
        assert!(letters("trained").is_ok());
        assert!(letters("words").is_err(), "nothing trained to stand in for");
        let twice = json!([{ "version": "1", "files": [file("model", 'a'), file("model", 'b')] }]);
        assert!(pack(twice).is_err());
    }
}
