//! Rebuilds `data/config/offices.json` from GovTech Nepal's directory.
//!
//! Their `directory.json` keeps every name and number exactly as an office's
//! site writes it. This turns that into what the app shows: one spelling per
//! province and district, 0-9 in phone numbers, one entry per number, and an
//! English name for every local level. `data/offices/names.json` holds the
//! names no rule gets right; everything else follows from the source, so an
//! update is one command and a diff to read.

use std::collections::{BTreeMap, BTreeSet};

use sajilo_core::config::check::{email, web_url};
use sajilo_core::config::offices::{
    Office, OfficeComplaints, OfficeEmail, OfficeKind, OfficePerson, OfficePhone, OfficeRole,
    OfficeSocial, OfficeStatus, OfficesPack, SocialNetwork,
};
use sajilo_core::places;
use serde::Deserialize;

#[derive(Deserialize)]
struct Source {
    meta: Meta,
    offices: Vec<Entry>,
}

#[derive(Deserialize)]
struct Meta {
    read_on: String,
}

#[derive(Deserialize)]
struct Entry {
    id: String,
    group: String,
    name_ne: String,
    name_en: String,
    province: String,
    district: String,
    website: String,
    status: String,
    address: String,
    phones: Vec<Line>,
    toll_free: Vec<Line>,
    #[serde(default)]
    whatsapp: String,
    #[serde(default)]
    viber: String,
    #[serde(default)]
    fax: String,
    emails: Vec<Email>,
    #[serde(default)]
    social: BTreeMap<String, String>,
    people: Vec<Person>,
    complaints: Vec<Complaint>,
    keywords: String,
    formerly: Vec<String>,
    sources: Vec<String>,
}

#[derive(Deserialize)]
struct Line {
    label: String,
    number: String,
    tel: String,
}

#[derive(Deserialize)]
struct Email {
    label: String,
    email: String,
}

#[derive(Deserialize)]
struct Person {
    roles: Vec<String>,
    role_as_written: String,
    name: String,
    title: String,
    phone: String,
    tel: String,
    email: String,
}

#[derive(Deserialize)]
struct Complaint {
    url: String,
    phone: String,
    email: String,
}

/// Names and places corrected by hand, by office id.
#[derive(Deserialize)]
pub struct Names {
    en: BTreeMap<String, String>,
    ne: BTreeMap<String, String>,
    district: BTreeMap<String, String>,
}

/// The pack, and what was left out of it and why.
pub fn import(source: &str, names: &str) -> Result<(OfficesPack, Vec<String>), String> {
    let source: Source = serde_json::from_str(source).map_err(|e| format!("the source: {e}"))?;
    let names: Names = serde_json::from_str(names).map_err(|e| format!("names.json: {e}"))?;
    let known: BTreeSet<&str> = source.offices.iter().map(|o| o.id.as_str()).collect();
    let mut notes: Vec<String> = names
        .en
        .keys()
        .chain(names.ne.keys())
        .chain(names.district.keys())
        .filter(|id| !known.contains(id.as_str()))
        .map(|id| format!("names.json: {id} is no longer in the source"))
        .collect();
    // "Under the Ministry of Finance" names its parent in English.
    let by_name: BTreeMap<&str, &str> = source
        .offices
        .iter()
        .map(|o| (o.name_en.as_str(), o.id.as_str()))
        .collect();
    let offices = source
        .offices
        .iter()
        .map(|entry| office(entry, &names, &by_name, &mut notes))
        .collect::<Result<_, _>>()?;
    let pack = OfficesPack {
        read_on: source.meta.read_on,
        offices,
    };
    Ok((pack, notes))
}

/// One office per line, so a correction is a one-line diff.
pub fn to_json(pack: &OfficesPack) -> Result<String, String> {
    let lines = pack
        .offices
        .iter()
        .map(serde_json::to_string)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "{{\"readOn\":\"{}\",\"offices\":[\n{}\n]}}\n",
        pack.read_on,
        lines.join(",\n")
    ))
}

fn office(
    entry: &Entry,
    names: &Names,
    by_name: &BTreeMap<&str, &str>,
    notes: &mut Vec<String>,
) -> Result<Office, String> {
    let id = &entry.id;
    let (kind, under) = kind_of(&entry.group, by_name).map_err(|e| format!("{id}: {e}"))?;
    let district = names
        .district
        .get(id)
        .map_or(entry.district.as_str(), String::as_str);
    let district = (!district.is_empty())
        .then(|| district_of(district).ok_or_else(|| format!("{id}: no district {district}")))
        .transpose()?;
    let province = district
        .map(|place| place.province.clone())
        .or_else(|| non_empty(&entry.province));

    let mut link = |what: &str, url: &str| {
        let url = non_empty(url)?;
        match web_url(what, &url) {
            Ok(()) => Some(url),
            Err(error) => {
                notes.push(format!("{id}: left out: {error} ({url})"));
                None
            }
        }
    };
    let website = link("website", &entry.website);
    let complaint_page = complaint_page(entry).and_then(|url| link("complaints", url));
    let social = entry
        .social
        .iter()
        .filter_map(|(network, url)| social(network, url))
        .collect();
    // Worth keeping only when it isn't the office's own site.
    let source = entry
        .sources
        .first()
        .filter(|page| host(page) != host(&entry.website))
        .and_then(|page| link("source", page));

    let mut address = |written: &str| {
        // One office types its address with Devanagari digits.
        let address = non_empty(&ascii_digits(written))?;
        match email("email", &address) {
            Ok(()) => Some(address),
            Err(error) => {
                notes.push(format!("{id}: left out: {error} ({address})"));
                None
            }
        }
    };
    let mut emails: Vec<OfficeEmail> = Vec::new();
    for line in &entry.emails {
        if let Some(address) = address(&line.email)
            && !emails.iter().any(|email| email.address == address)
        {
            emails.push(OfficeEmail {
                address,
                label: label(&line.label),
            });
        }
    }
    let people: Vec<OfficePerson> = entry
        .people
        .iter()
        .filter(|written| !written.name.trim().is_empty())
        .map(|written| person(written, address(&written.email)))
        .collect();
    let complaints = complaints(entry, complaint_page, &people, address);
    let mut keywords = vec![entry.keywords.clone()];
    keywords.extend(entry.formerly.iter().cloned());

    Ok(Office {
        id: id.clone(),
        kind,
        name: name_en(entry, kind, names, district)?,
        name_ne: name_ne(entry, kind, names, district),
        under,
        province,
        district: district.map(|place| place.district.clone()),
        website,
        address: non_empty(&tidy(&entry.address)),
        phones: phones(entry),
        whatsapp: chat(&entry.whatsapp),
        viber: chat(&entry.viber),
        fax: non_empty(&tidy(&ascii_digits(&entry.fax)))
            .into_iter()
            .collect(),
        emails,
        people,
        complaints,
        social,
        keywords: non_empty(&tidy(&keywords.join(" "))),
        status: match entry.status.as_str() {
            "live" => OfficeStatus::Live,
            "listed" => OfficeStatus::Listed,
            "unconfirmed" => OfficeStatus::Unconfirmed,
            other => return Err(format!("{id}: unknown status {other}")),
        },
        source,
    })
}

fn kind_of(
    group: &str,
    by_name: &BTreeMap<&str, &str>,
) -> Result<(OfficeKind, Option<String>), String> {
    let parent = |name: &str| {
        by_name
            .get(name)
            .map(|id| Some((*id).to_owned()))
            .ok_or_else(|| format!("no office is called {name}"))
    };
    if group.starts_with("Nepal's missions abroad") {
        return Ok((OfficeKind::Mission, None));
    }
    if let Some(name) = group
        .strip_prefix("Under the ")
        .or_else(|| group.strip_prefix("Linked by the "))
    {
        return Ok((OfficeKind::Department, parent(name)?));
    }
    let kind = match group {
        "Head of state" => OfficeKind::HeadOfState,
        "Prime Minister's Office" => OfficeKind::PrimeMinister,
        "Federal Parliament" => OfficeKind::Parliament,
        "Judiciary and law" => OfficeKind::Judiciary,
        "Ministry" => OfficeKind::Ministry,
        "Constitutional body" => OfficeKind::ConstitutionalBody,
        "Other commission" => OfficeKind::Commission,
        "Authority and board" => OfficeKind::Authority,
        "Department and service" => OfficeKind::Service,
        "Fund" => OfficeKind::Fund,
        "Public utility and company" => OfficeKind::Company,
        "Regulator" => OfficeKind::Regulator,
        "Province Head's Office" => OfficeKind::ProvinceHead,
        "Chief Minister's Office" => OfficeKind::ChiefMinister,
        "Provincial Assembly" => OfficeKind::ProvincialAssembly,
        "Provincial Public Service Commission" => OfficeKind::ProvincialServiceCommission,
        "Provincial ministry" => OfficeKind::ProvincialMinistry,
        "District Administration Office" => OfficeKind::DistrictAdministration,
        "District Coordination Committee" => OfficeKind::DistrictCoordination,
        "Area Administration Office" => OfficeKind::AreaAdministration,
        "Border Administration Office" => OfficeKind::BorderAdministration,
        "Metropolitan city" => OfficeKind::MetropolitanCity,
        "Sub-metropolitan city" => OfficeKind::SubMetropolitanCity,
        "Municipality" => OfficeKind::Municipality,
        "Rural municipality" => OfficeKind::RuralMunicipality,
        other => return Err(format!("unknown group {other:?}")),
    };
    Ok((kind, None))
}

/// The source spells out the two halves of the old Nawalparasi.
fn district_of(name: &str) -> Option<&'static places::Place> {
    let name = match name {
        "Nawalparasi (Bardaghat Susta East)" => "Nawalpur",
        "Nawalparasi (Bardaghat Susta West)" => "Nawalparasi West",
        other => other,
    };
    places::all().iter().find(|place| place.district == name)
}

// ------------------------------------------------------------------- names

/// How a district's offices and local levels are called: these are named by
/// their place, and the source has only "Municipality in … district".
fn place_label(kind: OfficeKind) -> Option<(&'static str, &'static str)> {
    Some(match kind {
        OfficeKind::DistrictAdministration => {
            ("District Administration Office", "जिल्ला प्रशासन कार्यालय")
        }
        OfficeKind::DistrictCoordination => {
            ("District Coordination Committee", "जिल्ला समन्वय समिति")
        }
        OfficeKind::AreaAdministration => ("Area Administration Office", "इलाका प्रशासन कार्यालय"),
        OfficeKind::BorderAdministration => ("Border Administration Office", "सीमा प्रशासन कार्यालय"),
        OfficeKind::MetropolitanCity => ("Metropolitan City", "महानगरपालिका"),
        OfficeKind::SubMetropolitanCity => ("Sub-Metropolitan City", "उपमहानगरपालिका"),
        OfficeKind::Municipality => ("Municipality", "नगरपालिका"),
        OfficeKind::RuralMunicipality => ("Rural Municipality", "गाउँपालिका"),
        _ => return None,
    })
}

fn name_en(
    entry: &Entry,
    kind: OfficeKind,
    names: &Names,
    district: Option<&places::Place>,
) -> Result<String, String> {
    let by_hand = names.en.get(&entry.id);
    let Some((label, _)) = place_label(kind) else {
        return Ok(by_hand.cloned().unwrap_or_else(|| {
            let name = tidy(&entry.name_en);
            if kind.is_provincial() {
                without_province(&name, &format!("{} Province", entry.province))
            } else {
                name
            }
        }));
    };
    let place = match (kind, by_hand) {
        (OfficeKind::DistrictAdministration | OfficeKind::DistrictCoordination, _) => {
            district.map(|place| place.district.clone())
        }
        (_, Some(name)) => Some(name.clone()),
        _ => place_in_address(&entry.website),
    }
    .ok_or_else(|| {
        format!(
            "{}: {} has no English name; add one to data/offices/names.json",
            entry.id, entry.name_ne
        )
    })?;
    Ok(if is_local_level(kind) {
        format!("{place} {label}")
    } else {
        format!("{label}, {place}")
    })
}

fn is_local_level(kind: OfficeKind) -> bool {
    matches!(
        kind,
        OfficeKind::MetropolitanCity
            | OfficeKind::SubMetropolitanCity
            | OfficeKind::Municipality
            | OfficeKind::RuralMunicipality
    )
}

fn name_ne(
    entry: &Entry,
    kind: OfficeKind,
    names: &Names,
    district: Option<&places::Place>,
) -> String {
    if let Some(name) = names.ne.get(&entry.id) {
        return name.clone();
    }
    let name = tidy(&entry.name_ne);
    match kind {
        OfficeKind::DistrictAdministration | OfficeKind::DistrictCoordination => {
            let label = place_label(kind).map_or("", |(_, ne)| ne);
            let place = district.map_or("", |place| place.district_ne.as_str());
            format!("{label}, {place}")
        }
        OfficeKind::AreaAdministration | OfficeKind::BorderAdministration => {
            // "…कार्यालय, दमक, झापा": the first place is the office's own.
            let place = name.split_once("कार्यालय").map_or("", |(_, rest)| rest);
            let place = place
                .split([',', ' '])
                .find(|word| !word.is_empty())
                .unwrap_or_default();
            format!("{}, {place}", place_label(kind).map_or("", |(_, ne)| ne))
        }
        _ if is_local_level(kind) => {
            // Some lists add the district, or "को कार्यालय", after the name.
            const END: &str = "पालिका";
            name.find(END)
                .map_or(name.as_str(), |at| &name[..at + END.len()])
                .to_owned()
        }
        _ if kind.is_provincial() => {
            // Only the Chief Minister's offices put the province's name first.
            let name = name
                .split_once("प्रदेश सरकार ")
                .map_or(name.as_str(), |(_, n)| n);
            let province = places::all()
                .iter()
                .find(|place| place.province == entry.province)
                .map_or("", |place| place.province_ne.trim_end_matches(" प्रदेश"));
            without_province(name, &format!("{province} प्रदेश"))
        }
        _ => name,
    }
}

/// "Ministry of Health (Gandaki Province)" and "…, Gandaki Province" as
/// "Ministry of Health": the app shows the province beside it.
fn without_province(name: &str, province: &str) -> String {
    name.replace(&format!("({province})"), "")
        .trim()
        .trim_end_matches(province)
        .trim_end_matches([',', ' '])
        .to_owned()
}

/// `tokhamun.gov.np` is Tokha's, `kalikamunrasuwa.gov.np` is Kalika in Rasuwa,
/// and `aaodamak.moha.gov.np` the area office in Damak.
fn place_in_address(website: &str) -> Option<String> {
    let host = host(website);
    let slug = host.split('.').next()?;
    let place = ["aao", "bao", "isc"]
        .iter()
        .find_map(|prefix| slug.strip_prefix(prefix))
        .or_else(|| {
            slug.match_indices("mun")
                .filter(|(at, _)| *at > 0)
                .find_map(|(at, mun)| {
                    let rest = &slug[at + mun.len()..];
                    (rest.is_empty() || is_district_slug(rest)).then_some(&slug[..at])
                })
        })?;
    let mut letters = place.chars();
    let first = letters.next()?.to_ascii_uppercase();
    Some(std::iter::once(first).chain(letters).collect())
}

fn is_district_slug(slug: &str) -> bool {
    // As the addresses spell them, where that isn't how the map does.
    ["makawanpur", "sindhupalchowk", "rukum"].contains(&slug)
        || places::all()
            .iter()
            .any(|place| place.district.eq_ignore_ascii_case(slug))
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.strip_prefix("www.").unwrap_or(host)
}

/// One line, single spaces, and the Devanagari typing slips the lists repeat.
fn tidy(text: &str) -> String {
    let text: String = text
        .chars()
        // Joiners, direction marks and byte-order marks: invisible, and they
        // stop a search from matching.
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{feff}'))
        .collect();
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace("\u{93e}\u{947}", "\u{94b}") // ा + े typed for ो
        .replace("\u{93e}\u{948}", "\u{94c}") // ा + ै typed for ौ
        .replace("\u{901}\u{901}", "\u{901}")
        .replace("गाँउपालिका", "गाउँपालिका")
        .replace(" ,", ",")
}

fn non_empty(text: &str) -> Option<String> {
    (!text.trim().is_empty()).then(|| text.trim().to_owned())
}

// ------------------------------------------------------------------ phones

/// Whether two entries are one line, however each is written.
fn same(a: &OfficePhone, b: &OfficePhone) -> bool {
    match (&a.tel, &b.tel) {
        (Some(a), Some(b)) => a == b,
        _ => a.number == b.number,
    }
}

fn phones(entry: &Entry) -> Vec<OfficePhone> {
    let mut lines: Vec<OfficePhone> = Vec::new();
    let sources = [(&entry.toll_free, true), (&entry.phones, false)];
    for (source, toll_free) in sources {
        for line in source {
            for phone in split_numbers(&line.number, &line.tel) {
                if lines.iter().any(|other| same(other, &phone)) {
                    continue;
                }
                lines.push(OfficePhone {
                    label: label(&line.label).or(phone.label),
                    toll_free,
                    ..phone
                });
            }
        }
    }
    lines
}

/// What a number or an email is for, when its label says: "Lalitpur Branch".
/// Not one that only says it is a number, nor that it is toll-free, which the
/// source marks itself and some offices write beside an ordinary mobile.
fn label(written: &str) -> Option<String> {
    const SAYS_NOTHING: [&str; 28] = [
        "phone",
        "telephone",
        "tel",
        "contact",
        "number",
        "no",
        "toll",
        "free",
        "tollfree",
        "फोन",
        "टेलिफोन",
        "सम्पर्क",
        "नम्बर",
        "नं",
        "न",
        "टोल",
        "फ्री",
        "फ्रि",
        "email",
        "e",
        "mail",
        "address",
        "इमेल",
        "ईमेल",
        "ई",
        "मेल",
        "ठेगाना",
        "official",
    ];
    let label = tidy(written);
    let says_something = label
        .split(|c: char| c.is_whitespace() || matches!(c, '.' | '-' | '–' | ':' | 'ः' | '(' | ')'))
        .filter(|word| !word.is_empty())
        .any(|word| !SAYS_NOTHING.contains(&word.to_lowercase().as_str()));
    says_something.then_some(label)
}

/// A WhatsApp or Viber number, written as a number or as a link to chat with
/// it ("https://wa.me/9779851145045").
fn chat(written: &str) -> Option<OfficePhone> {
    let digits = written
        .contains("://")
        .then(|| written.rsplit(['/', '=']).next().unwrap_or_default());
    let number = digits.map_or_else(|| written.to_owned(), |digits| format!("+{digits}"));
    split_numbers(&number, "").into_iter().next()
}

/// The page to complain on: the office's own before Hello Sarkar's, which
/// most offices link too. One site links its complaint system's admin page,
/// and some the page that tracks a complaint already filed.
fn complaint_page(entry: &Entry) -> Option<&str> {
    const HELLO_SARKAR: &str = "gunaso.opmcm.gov.np";
    let pages = || {
        entry
            .complaints
            .iter()
            .map(|complaint| complaint.url.as_str())
            .filter(|url| !url.is_empty() && !url.contains("/admin/") && !url.contains("/track"))
    };
    pages()
        .find(|url| host(url) != HELLO_SARKAR)
        .or_else(|| pages().next())
}

/// Where else complaints go, leaving out what is already on the card under
/// the officer named for them.
fn complaints(
    entry: &Entry,
    url: Option<String>,
    people: &[OfficePerson],
    mut address: impl FnMut(&str) -> Option<String>,
) -> Option<OfficeComplaints> {
    let officers = || {
        people
            .iter()
            .filter(|person| person.roles.contains(&OfficeRole::GrievanceOfficer))
    };
    let mut phones: Vec<OfficePhone> = Vec::new();
    let mut emails: Vec<String> = Vec::new();
    for complaint in &entry.complaints {
        // "1111" is a hotline: short, and whole as it is.
        let digits = ascii_digits(complaint.phone.trim());
        let is_hotline =
            (3..=4).contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_digit());
        let tel = if is_hotline { digits.as_str() } else { "" };
        for phone in split_numbers(&complaint.phone, tel) {
            if !officers()
                .flat_map(|p| &p.phones)
                .chain(&phones)
                .any(|other| same(other, &phone))
            {
                phones.push(phone);
            }
        }
        if let Some(email) = address(&complaint.email)
            && !emails.contains(&email)
            && !officers().any(|person| person.email.as_ref() == Some(&email))
        {
            emails.push(email);
        }
    }
    let any = url.is_some() || !phones.is_empty() || !emails.is_empty();
    any.then_some(OfficeComplaints {
        url,
        phones,
        emails,
    })
}

/// A page on a network, at the one address each network uses now.
fn social(network: &str, url: &str) -> Option<OfficeSocial> {
    let network = match network {
        "facebook" => SocialNetwork::Facebook,
        "x" => SocialNetwork::X,
        "youtube" => SocialNetwork::Youtube,
        "instagram" => SocialNetwork::Instagram,
        "tiktok" => SocialNetwork::Tiktok,
        "linkedin" => SocialNetwork::Linkedin,
        _ => return None,
    };
    let (_, rest) = url.split_once("://")?;
    let (_, path) = rest.split_once('/')?;
    // Pasted from the page's own admin view.
    let path = path.trim_end_matches("?modal=admin_todo_tour");
    (!path.is_empty()).then(|| OfficeSocial {
        network,
        url: format!("https://www.{}/{path}", network.host()),
    })
}

fn person(person: &Person, email: Option<String>) -> OfficePerson {
    let mut roles: Vec<OfficeRole> = person
        .roles
        .iter()
        .map(|role| match role.as_str() {
            "office_head" => OfficeRole::Head,
            "spokesperson" => OfficeRole::Spokesperson,
            "assistant_spokesperson" => OfficeRole::AssistantSpokesperson,
            "information_officer" => OfficeRole::InformationOfficer,
            "grievance_officer" => OfficeRole::GrievanceOfficer,
            _ => OfficeRole::Other,
        })
        .collect();
    if roles.is_empty() {
        roles.push(OfficeRole::Other);
    }
    let title = non_empty(&tidy(&person.title));
    let post = non_empty(&tidy(&person.role_as_written)).or_else(|| title.clone());
    OfficePerson {
        name: tidy(&person.name),
        roles,
        title: title.filter(|title| post.as_ref() != Some(title)),
        post,
        phones: split_numbers(&person.phone, &person.tel),
        email,
    }
}

/// "9851275611, 01-4200537" as two lines to dial. A line that isn't made of
/// whole numbers ("4200182/183", "… Ext. 12") stays as it was written, with
/// nothing to dial: guessing which part to call would be worse.
fn split_numbers(written: &str, tel: &str) -> Vec<OfficePhone> {
    let written = tidy(&ascii_digits(written));
    if written.is_empty() {
        return Vec::new();
    }
    let parts: Vec<&str> = written
        .split([',', ';', '/', '|'])
        .flat_map(|part| part.split(" or "))
        .flat_map(split_pair)
        .collect();
    let lines: Option<Vec<OfficePhone>> = parts
        .iter()
        .map(|part| {
            // "Mobile: 9851371415"
            let (name, number) = part.rsplit_once(':').unwrap_or(("", part));
            Some(OfficePhone {
                label: label(name),
                number: number.trim().to_owned(),
                tel: Some(dialable(number)?),
                toll_free: false,
            })
        })
        .collect();
    lines.unwrap_or_else(|| {
        vec![OfficePhone {
            label: None,
            tel: non_empty(tel),
            number: written,
            toll_free: false,
        }]
    })
}

/// "025-570970 9842419202": two numbers with only a space between them.
fn split_pair(part: &str) -> Vec<&str> {
    part.match_indices(' ')
        .map(|(at, _)| part.split_at(at))
        .find(|(a, b)| dialable(a).is_some() && dialable(b).is_some())
        .map_or_else(|| vec![part], |(a, b)| vec![a, b])
}

/// A whole Nepali number as `+977…`: a mobile, or a landline written with its
/// area code. Anything else, an extension or a bare local number, is `None`.
fn dialable(written: &str) -> Option<String> {
    let digits: String = written
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '(' | ')' | '.' | '–'))
        .collect();
    let digits = digits.strip_prefix('+').unwrap_or(&digits);
    if !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let digits = digits.strip_prefix("00").unwrap_or(digits);
    let national = digits.strip_prefix("977").filter(|rest| rest.len() >= 8);
    let trunk = national.unwrap_or(digits).strip_prefix('0');
    let subscriber = trunk.or(national).unwrap_or(digits);
    let mobile = subscriber.len() == 10
        && ["96", "97", "98"]
            .iter()
            .any(|prefix| subscriber.starts_with(prefix));
    let landline = subscriber.len() == 8
        && !subscriber.starts_with('0')
        && (trunk.is_some() || national.is_some());
    (mobile || landline).then(|| format!("+977{subscriber}"))
}

fn ascii_digits(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '०'..='९' => char::from(b'0' + (c as u32 - '०' as u32) as u8),
            c => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tels(written: &str) -> Vec<Option<String>> {
        split_numbers(written, "")
            .into_iter()
            .map(|phone| phone.tel)
            .collect()
    }

    #[test]
    fn a_label_that_only_says_phone_is_dropped() {
        for written in ["फोन नं.", "Phone No.", "टोल - फ्री", "टोल फ्री नं.", ""]
        {
            assert_eq!(label(written), None, "{written}");
        }
        for written in ["Lalitpur Branch", "NEOC Toll Free", "नागरिकता"] {
            assert_eq!(label(written).as_deref(), Some(written));
        }
    }

    #[test]
    fn a_chat_number_is_read_from_a_number_or_a_link() {
        for written in [
            "९८५१४०५०२१",
            "https://wa.me/9779851405021",
            "viber://chat?number=9779851405021",
        ] {
            let tel = chat(written).and_then(|phone| phone.tel);
            assert_eq!(tel.as_deref(), Some("+9779851405021"), "{written}");
        }
        assert_eq!(chat(""), None);
    }

    #[test]
    fn a_social_page_keeps_its_path_on_the_networks_own_address() {
        let url = |network, url| social(network, url).map(|page| page.url);
        assert_eq!(
            url("x", "https://twitter.com/hello_sarkar").as_deref(),
            Some("https://www.x.com/hello_sarkar")
        );
        assert_eq!(
            url("facebook", "http://facebook.com/dao/?modal=admin_todo_tour").as_deref(),
            Some("https://www.facebook.com/dao/")
        );
        assert_eq!(url("facebook", "https://www.facebook.com/"), None);
        assert_eq!(url("orkut", "https://orkut.com/dao"), None);
    }

    #[test]
    fn whole_numbers_become_lines_to_dial() {
        let some = |tel: &str| Some(tel.to_owned());
        assert_eq!(tels("+977-1-4200537"), [some("+97714200537")]);
        assert_eq!(tels("०१-४५४६३१३"), [some("+97714546313")]);
        assert_eq!(tels("00977-(0)1-5010015"), [some("+97715010015")]);
        assert_eq!(
            tels("9851275611,01-4200537"),
            [some("+9779851275611"), some("+97714200537")]
        );
        assert_eq!(
            tels("025-570970 9842419202"),
            [some("+97725570970"), some("+9779842419202")]
        );
        let labelled = split_numbers("Phone: 01-4210204; Mobile: 9851371415", "");
        assert_eq!(labelled[1].label.as_deref(), Some("Mobile"));
        assert_eq!(labelled[1].number, "9851371415");
    }

    #[test]
    fn a_partial_number_is_shown_but_never_dialled() {
        for written in [
            "4211870",
            "4200182/183/184",
            "014200263 (Ext 403)",
            "1-4200159",
        ] {
            let lines = split_numbers(written, "");
            assert_eq!(lines.len(), 1, "{written}");
            assert_eq!(lines[0].number, written);
            assert_eq!(lines[0].tel, None, "{written}");
        }
        // A short code: the source says what to dial.
        assert_eq!(
            split_numbers("१११२", "1112")[0].tel.as_deref(),
            Some("1112")
        );
    }

    #[test]
    fn a_local_level_is_named_by_its_address() {
        let place = |url| place_in_address(url);
        assert_eq!(
            place("http://www.tokhamun.gov.np/").as_deref(),
            Some("Tokha")
        );
        assert_eq!(
            place("https://kalikamunrasuwa.gov.np").as_deref(),
            Some("Kalika")
        );
        // "mun" inside the name is not the end of it.
        assert_eq!(
            place("https://yamunamaimun.gov.np/").as_deref(),
            Some("Yamunamai")
        );
        assert_eq!(
            place("https://aaodamak.moha.gov.np/").as_deref(),
            Some("Damak")
        );
        assert_eq!(place("https://lmc.gov.np/"), None);
    }

    #[test]
    fn typing_slips_and_invisible_marks_are_tidied() {
        assert_eq!(tidy("टाेखा  नगरपालिका"), "टोखा नगरपालिका");
        assert_eq!(tidy("बेलडाँडी गाँउपालिका"), "बेलडाँडी गाउँपालिका");
        assert_eq!(tidy("मन्\u{200d}त्रालय"), "मन्त्रालय");
    }
}
