//! Records the answers the landing page's embedded app plays back.
//!
//! The landing page does not ship screenshots. It embeds the real desktop UI —
//! the same React tree, the same stylesheet — with the Tauri IPC layer swapped
//! for a recording. This binary makes that recording, and it makes it the only
//! way it can be trusted: by running the same `sajilo-core` calendar engine and
//! the same `sajilo-providers` parsers the desktop app runs, over the fixtures
//! in `fixtures/`. Nothing here is hand-written sample data, so nothing here can
//! describe a product that does not exist.
//!
//! Everything is pinned to `RECORDED_ON` so two runs produce identical bytes and
//! a regenerated file shows a real diff rather than a timestamp churn. The
//! showcase shifts the instants forward at load time, which is why a recorded
//! headline still reads "2 hours ago" a year from now.
//!
//! ```sh
//! cargo run -p sajilo-showcase-data
//! ```

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Utc};
use sajilo_api::news::NewsSource;
use sajilo_api::news::NewsSourceInfo;
use sajilo_core::NepaliDate;
use sajilo_core::calendar::bikram_sambat as bs;
use sajilo_core::calendar::events::{FIRST_EVENT_YEAR, LAST_EVENT_YEAR, events};
use sajilo_core::calendar::month::month;
use sajilo_core::calendar::weekly_holiday::weekly_holiday;
use sajilo_core::calendar::{panchanga, upcoming};
use sajilo_providers::{
    cdsc, crypto, dividends, fenegosida, fund_nav_history, hamropatro, kalimati, kantipur,
    market_status, mutual_funds, nepalipatro, nepse_intraday, noc, nrb, open_meteo, ratopati, rss,
    sharesansar,
};
use serde::Serialize;
use serde_json::{Value, json};

/// The day the showcase depicts. A calendar app has to be *on* a date, and a
/// recording has to be on a fixed one, so this is the day the fixtures in
/// `fixtures/` were themselves captured — the app is shown telling the truth
/// about a real Nepali day rather than about no day at all.
const RECORDED_ON: &str = "2026-08-26T14:20:00Z";

/// How many headlines the desktop app asks its feeds for.
const NEWS_LIMIT: usize = 60;

fn main() {
    let now: DateTime<Utc> = RECORDED_ON.parse().expect("RECORDED_ON is a valid instant");
    let root = repo_root();

    let mut commands = BTreeMap::<String, Value>::new();
    calendar(&mut commands, now);
    let holidays = holiday_year(now);
    modules(&mut commands, &root, now);
    tools(&mut commands);
    system(&mut commands);
    grouped_numbers(&mut commands);
    // After the grouping pass: coordinates and elevations are never written
    // through `group_number`, so they must not add hundreds of entries to it.
    commands.insert(
        "list_places".to_owned(),
        serde_json::to_value(sajilo_core::places::all()).expect("places serialise"),
    );

    let document = json!({
        "recordedAt": now.to_rfc3339(),
        "commands": commands,
        "holidayYear": holidays,
    });

    let destination = root.join("apps/showcase/src/data/scenes.json");
    let mut text = serde_json::to_string_pretty(&document).expect("the document is plain JSON");
    text.push('\n');
    std::fs::write(&destination, text).expect("the showcase data directory exists");

    println!(
        "wrote {} commands to {}",
        commands.len(),
        destination.display()
    );

    let archive = root.join("apps/showcase/src/data/calendar.json");
    let months = calendar_archive(&archive);
    println!("wrote {months} calendar months to {}", archive.display());
}

// ---------------------------------------------------------- calendar archive

/// The landing site's calendar pages: every Bikram Sambat month the bundled
/// events cover, day by day — the English date, the weekday, the tithi, the
/// festivals, and whether it is a holiday. Not an app command, and not part of
/// `scenes.json`, so the embedded app never loads it.
///
/// Written one month per line: a compact file (the site reads it at build time
/// only) that still diffs month by month when the calendar data is corrected.
/// Returns how many months were written.
fn calendar_archive(destination: &Path) -> usize {
    let mut lines = Vec::new();
    for year in FIRST_EVENT_YEAR..=LAST_EVENT_YEAR {
        for month in 1..=12 {
            lines.push(archive_month(year, month).to_string());
        }
    }
    let count = lines.len();
    let text = format!(
        "{{\"firstYear\":{FIRST_EVENT_YEAR},\"lastYear\":{LAST_EVENT_YEAR},\"months\":[\n{}\n]}}\n",
        lines.join(",\n")
    );
    std::fs::write(destination, text).expect("the showcase data directory exists");
    count
}

/// One BS month, as the engine and the bundled events describe it.
fn archive_month(year: i32, month: u32) -> Value {
    let first = NepaliDate::new(year, month, 1);
    let length = bs::days_in_month(year, month).expect("event years are inside the BS table");
    let length = u32::try_from(length).expect("a month has a positive length");
    let mut events = events(year, month);

    let days: Vec<Value> = (1..=length)
        .map(|day| {
            let ad = bs::gregorian_date_from(NepaliDate::new(year, month, day))
                .expect("every day of a month in the table converts");
            let event = events.remove(&day);
            let weekly = weekly_holiday(ad).map(|holiday| match holiday {
                sajilo_core::calendar::weekly_holiday::WeeklyHoliday::Saturday => "saturday",
                sajilo_core::calendar::weekly_holiday::WeeklyHoliday::Sunday => "sunday",
            });
            json!({
                "day": day,
                "ad": ad.to_string(),
                "weekday": ad.weekday().num_days_from_sunday(),
                "tithi": event.as_ref().and_then(|e| e.tithi.clone()),
                "events": event.as_ref().and_then(|e| e.name.clone()),
                "holiday": event.as_ref().is_some_and(|e| e.is_public_holiday),
                "weekly": weekly,
            })
        })
        .collect();

    json!({
        "year": year,
        "month": month,
        "nameNe": first.nepali_month_name(),
        "nameEn": first.english_month_name(),
        "days": days,
    })
}

/// Drops the precision that makes the almanac unreproducible across machines.
///
/// The almanac is the one recorded payload computed from trigonometry rather
/// than read from a fixture: moon illumination, the instant a tithi ends,
/// moonrise. `sin`, `cos` and `atan2` may disagree in their last bit between
/// one libm and another, so macOS and Linux produce figures that differ around
/// the seventeenth decimal and instants that differ by nanoseconds. That alone
/// failed CI's drift check on every push, however often the file was
/// regenerated — the recording was never stale, just unrepeatable.
///
/// None of those bits reach a person: the app shows an illumination percentage
/// and a clock time. Six decimals and whole seconds keep everything the UI
/// displays, while a real change to the engine — which moves figures, not
/// final bits — stays exactly as visible as before. Applied to the almanac
/// alone, so fixture-derived values are still recorded verbatim.
fn settle(value: Value) -> Value {
    match value {
        Value::Number(number) => match number.as_f64() {
            Some(float) if !number.is_i64() && !number.is_u64() => {
                let rounded = (float * 1e6).round() / 1e6;
                serde_json::Number::from_f64(rounded).map_or(Value::Null, Value::Number)
            }
            _ => Value::Number(number),
        },
        Value::String(text) => Value::String(whole_seconds(&text)),
        Value::Array(items) => Value::Array(items.into_iter().map(settle).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .map(|(key, held)| (key, settle(held)))
                .collect(),
        ),
        other => other,
    }
}

/// `2026-08-17T11:30:20.648437500Z` -> `2026-08-17T11:30:20Z`. Anything that is
/// not an RFC 3339 instant with a fractional part is handed back untouched.
fn whole_seconds(text: &str) -> String {
    let Some(dot) = text.find('.') else {
        return text.to_owned();
    };
    let tail_at = text[dot + 1..]
        .find(|character: char| !character.is_ascii_digit())
        .map_or(text.len(), |offset| dot + 1 + offset);
    let trimmed = format!("{}{}", &text[..dot], &text[tail_at..]);
    match DateTime::parse_from_rfc3339(&trimmed) {
        Ok(_) => trimmed,
        Err(_) => text.to_owned(),
    }
}

/// `CARGO_MANIFEST_DIR` is `apps/showcase-data`; the fixtures are two levels up.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the crate sits two levels below the repository root")
        .to_path_buf()
}

fn insert<T: Serialize>(commands: &mut BTreeMap<String, Value>, key: &str, value: &T) {
    commands.insert(
        key.to_owned(),
        serde_json::to_value(value).expect("every recorded payload is a serde type"),
    );
}

/// A module that could not be parsed is recorded as the failure the desktop app
/// would itself show. Silently dropping it would let the landing page claim a
/// screen works when the parser behind it has broken.
fn load_state<T: Serialize, E: std::fmt::Display>(result: Result<T, E>) -> Value {
    match result {
        Ok(value) => json!({ "status": "fresh", "value": value }),
        Err(error) => json!({ "status": "failed", "value": error.to_string() }),
    }
}

/// The landing page's holiday count: every named public holiday from today to
/// the end of the BS year after it, month by month. Not an app command — the
/// app lists festivals a dozen at a time — so it sits beside `commands` rather
/// than inside them, where the showcase stub would never be asked for it.
fn holiday_year(now: DateTime<Utc>) -> Value {
    let gregorian = now.date_naive();
    let today = bs::nepali_date_from(gregorian).expect("the recorded day is inside the BS table");
    let mut months = Vec::new();
    let mut first = NepaliDate::new(today.year, today.month, 1);
    for _ in 0..12 {
        let days = bs::days_in_month(first.year, first.month)
            .expect("a year ahead of the recorded day is inside the table");
        let holidays: Vec<Value> = events(first.year, first.month)
            .into_iter()
            .filter(|(_, event)| event.is_public_holiday)
            .filter_map(|(day, event)| {
                let name = event.name?;
                let date = NepaliDate::new(first.year, first.month, day);
                let ad = bs::gregorian_date_from(date).ok()?;
                Some(json!({
                    "day": day,
                    "name": name,
                    "gregorian": ad.to_string(),
                    "daysAway": (ad - gregorian).num_days(),
                }))
            })
            .collect();
        months.push(json!({
            "year": first.year,
            "month": first.month,
            "name": first.nepali_month_name(),
            "days": days,
            // Sunday = 0, so the page can shade Saturdays without doing any
            // BS arithmetic of its own.
            "firstWeekday": bs::gregorian_date_from(first)
                .expect("the month's first day converts")
                .weekday()
                .num_days_from_sunday(),
            "holidays": holidays,
        }));
        first = bs::adding_months(1, first).expect("the next month is inside the table");
    }
    json!({ "today": today, "months": months })
}

// ------------------------------------------------------------------ calendar

/// The calendar screens, computed rather than transcribed: the month grid, the
/// festivals on it, and the sunrise the day-detail screen reports are all the
/// engine's own output for `RECORDED_ON`.
fn calendar(commands: &mut BTreeMap<String, Value>, now: DateTime<Utc>) {
    let gregorian = now.date_naive();
    let today = bs::nepali_date_from(gregorian).expect("the recorded day is inside the BS table");

    insert(
        commands,
        "today",
        &json!({
            "nepali": today,
            "gregorian": gregorian.to_string(),
            "nepaliMonthName": today.nepali_month_name(),
            "englishMonthName": today.english_month_name(),
            "weekday": gregorian.weekday().num_days_from_sunday(),
        }),
    );

    // The month either side too, so paging the grid in the showcase moves
    // instead of hitting an empty answer.
    for offset in -1..=1 {
        let first = bs::adding_months(offset, NepaliDate::new(today.year, today.month, 1))
            .expect("one month either side of today is inside the table");
        let grid = month(first, today).expect("the engine can draw its own month");
        insert(
            commands,
            &format!("month_grid:{}:{}", first.year, first.month),
            &grid,
        );
        insert(
            commands,
            &format!("shift_month:{}:{}:{offset}", today.year, today.month),
            &first,
        );

        for (day, event) in events(first.year, first.month) {
            insert(
                commands,
                &format!("events_for:{}:{}:{day}", first.year, first.month),
                &event,
            );
        }
    }

    insert(
        commands,
        "upcoming_events",
        &upcoming::events(
            today,
            upcoming::DEFAULT_LIMIT,
            upcoming::DEFAULT_HORIZON_DAYS,
        ),
    );

    insert(
        commands,
        "supported_range",
        &json!({
            "firstYear": bs::FIRST_YEAR,
            "lastYear": bs::LAST_YEAR,
            "firstEventYear": FIRST_EVENT_YEAR,
            "lastEventYear": LAST_EVENT_YEAR,
        }),
    );

    // Sunrise, sunset and Rahu Kaal for the days the showcase can reach: today,
    // and every other day of the month the grid puts one tap away.
    let days_in_month = bs::days_in_month(today.year, today.month).unwrap_or(30);
    let days_in_month = u32::try_from(days_in_month).unwrap_or(30);
    for day in 1..=days_in_month {
        let date = NepaliDate::new(today.year, today.month, day);
        let Ok(ad) = bs::gregorian_date_from(date) else {
            continue;
        };
        if let Some(reading) = panchanga::panchanga_for(ad) {
            let reading =
                settle(serde_json::to_value(&reading).expect("the almanac is a serde type"));
            insert(commands, &format!("panchanga_for:{ad}"), &reading);
        }
    }

    // The date converter opens on today in both directions.
    let conversion = json!({
        "nepali": today,
        "gregorian": gregorian.to_string(),
        "nepaliMonthName": today.nepali_month_name(),
        "englishMonthName": today.english_month_name(),
        "weekday": gregorian.weekday().num_days_from_sunday(),
        "weeklyHoliday": weekly_holiday(gregorian),
    });
    insert(commands, "bs_to_ad", &conversion);
    insert(commands, "ad_to_bs", &conversion);

    personal(commands, now);
}

/// What the user's own screens show on a fresh install: nothing of anyone's,
/// and nothing invented.
fn personal(commands: &mut BTreeMap<String, Value>, now: DateTime<Utc>) {
    // Nobody's private notes belong on a marketing page, and an invented plan
    // would be a claim about a real day. Both plan lists are simply empty.
    insert(commands, "list_plans", &Value::Array(vec![]));
    insert(commands, "plans_for_day", &Value::Array(vec![]));
    insert(commands, "plan_days", &Value::Array(vec![]));

    // Focus measures one person's own screen time, so a visitor sees what a
    // fresh install shows: the engine's own snapshot of a day not yet begun.
    let mut focus_state = sajilo_core::focus::FocusState::default();
    insert(
        commands,
        "focus_snapshot",
        &sajilo_core::focus::snapshot(
            &mut focus_state,
            &sajilo_core::focus::FocusSettings::default(),
            now,
            now.with_timezone(&sajilo_core::nepal_time::offset())
                .naive_local(),
        ),
    );

    // Keeper holds documents — citizenship and passport numbers. There is no
    // version of that screen that is honest to populate on a public page, so it
    // shows the empty state it ships with.
    insert(
        commands,
        "keeper_snapshot",
        &json!({
            "people": [],
            "items": [],
            "records": [],
        }),
    );
}

// ------------------------------------------------------------------- modules

/// Every remote module, parsed out of the recorded upstream responses in
/// `fixtures/` by the parsers that read the live ones.
/// The crypto view's market list, and bitcoin's charts at every range. Only
/// bitcoin's are recorded; any other coin shows the same "unavailable" line
/// the app shows when a chart can't be reached.
fn record_crypto(
    commands: &mut BTreeMap<String, Value>,
    read: &dyn Fn(&str) -> String,
    now: DateTime<Utc>,
) {
    commands.insert(
        "get_crypto".to_owned(),
        load_state(crypto::list(
            crypto::parse_paprika_coins(&read("coinpaprika/tickers.json")),
            crypto::parse_binance_coins(&read("binance/symbol-list.json")),
            now,
        )),
    );
    for days in crypto::CHART_DAYS {
        commands.insert(
            format!("get_crypto_chart:btc-bitcoin:{days}"),
            load_state(crypto::parse_binance_chart(
                &read(&format!("binance/klines-btc-{days}.json")),
                "btc-bitcoin",
                days,
                now,
            )),
        );
    }
    commands.insert(
        "get_crypto_chart".to_owned(),
        json!({ "status": "unavailable" }),
    );
}

/// The Notes tab as a new install sees it: the three folders it starts with
/// and the welcome note the app itself writes, read by the same
/// `sajilo_core::notes` parser the app reads every note with. Nothing a user
/// wrote is shown; there is no user.
fn record_notes(commands: &mut BTreeMap<String, Value>, now: DateTime<Utc>) {
    use sajilo_api::notes::{NoteDocument, NoteFolder, NoteSummary, NoteTask, NotesList};
    use sajilo_core::focus::Language;

    let body = sajilo_core::notes::welcome_note(Language::En);
    let facts = sajilo_core::notes::facts(body);
    let stamp = now.to_rfc3339();
    let folder = |id: &str, name: &str, role: &str, count: u32| NoteFolder {
        id: id.to_owned(),
        name: name.to_owned(),
        role: role.to_owned(),
        count,
    };
    let list = NotesList {
        folders: vec![
            folder("daily", "Daily", "daily", 0),
            folder("office", "Office", "user", 0),
            folder("personal", "Personal", "user", 1),
        ],
        notes: vec![NoteSummary {
            id: "welcome".to_owned(),
            folder_id: "personal".to_owned(),
            title: facts.title,
            preview: facts.preview,
            tags: facts.tags,
            open_tasks: facts.open_tasks,
            done_tasks: facts.done_tasks,
            pinned: false,
            created_at: stamp.clone(),
            updated_at: stamp,
            group: "today".to_owned(),
            group_label: "Today".to_owned(),
            next_reminder: None,
        }],
        trash_count: 0,
    };
    let document = NoteDocument {
        id: "welcome".to_owned(),
        folder_id: "personal".to_owned(),
        body: body.to_owned(),
        revision: 1,
        cursor: Some(0),
        linked_from: Vec::new(),
        reminders: Vec::new(),
    };
    commands.insert(
        "notes_list".to_owned(),
        serde_json::to_value(&list).expect("notes list"),
    );
    commands.insert(
        "notes_open:welcome".to_owned(),
        serde_json::to_value(&document).expect("note"),
    );

    // Links, as a new install sees it: nothing saved yet. No link is made
    // up for the page; it shows the empty state the app really starts with.
    let links = sajilo_api::links::LinksList {
        folder_id: "links".to_owned(),
        folders: Vec::new(),
        links: Vec::new(),
    };
    commands.insert(
        "links_list".to_owned(),
        serde_json::to_value(&links).expect("links list"),
    );

    // The welcome note's open checklist items, as Tasks lists them. Its items
    // carry no `@date`, so they sit under "No date".
    let today = now
        .with_timezone(&sajilo_core::nepal_time::offset())
        .date_naive();
    let tasks: Vec<NoteTask> = sajilo_core::notes::tasks(body, today)
        .into_iter()
        .filter(|task| !task.done)
        .map(|task| NoteTask {
            note_id: "welcome".to_owned(),
            note_title: sajilo_core::notes::facts(body).title,
            folder_id: "personal".to_owned(),
            line: u32::try_from(task.line).unwrap_or(u32::MAX),
            text: task.text,
            due: None,
            due_label: String::new(),
            group: "none".to_owned(),
            group_label: "No date".to_owned(),
        })
        .collect();
    commands.insert(
        "notes_tasks".to_owned(),
        serde_json::to_value(&tasks).expect("tasks"),
    );
}

fn modules(commands: &mut BTreeMap<String, Value>, root: &Path, now: DateTime<Utc>) {
    let read = |relative: &str| -> String {
        std::fs::read_to_string(root.join("fixtures").join(relative))
            .unwrap_or_else(|error| panic!("fixtures/{relative}: {error}"))
    };

    // -- news
    let feeds = [
        ("rss/onlinekhabar.xml", NewsSource::OnlineKhabar),
        ("rss/gorkhapatra.xml", NewsSource::Gorkhapatra),
        ("rss/kathmandupost.xml", NewsSource::KathmanduPost),
    ];
    let mut parsed: Vec<Vec<_>> = feeds
        .iter()
        .map(|(path, source)| rss::parser::parse(&read(path), *source, NEWS_LIMIT))
        .collect();
    parsed.push(kantipur::parse(&read("kantipur/newslist.json"), NEWS_LIMIT));

    let items = rss::newest_first(rss::interleave(&parsed, NEWS_LIMIT));
    commands.insert(
        "get_news".to_owned(),
        json!({ "status": "fresh", "value": {
            "items": items,
            "failedSources": [],
            "freshness": { "fetchedAt": now, "sourceTimestamp": Value::Null },
        }}),
    );
    insert(commands, "news_sources", &NewsSourceInfo::catalog());

    // -- bazar
    commands.insert(
        "get_bazar".to_owned(),
        json!({
            "metals": load_state(fenegosida::parse(&read("fenegosida/today.json"), now)),
            "fuel": load_state(noc::parse(&read("noc/fuel-prices.json"), now)),
            "vegetables": load_state(kalimati::parse(&read("kalimati/prices.html"), now)),
        }),
    );

    // -- the rest, one recorded upstream each
    commands.insert(
        "get_stocks".to_owned(),
        load_state(
            sharesansar::parse(
                &read("sharesansar/market.html"),
                &read("sharesansar/prices.html"),
                now,
            )
            .map(|mut snapshot| {
                // The live fetch joins this companion endpoint onto the price
                // snapshot; the recording does the same from its own fixture.
                snapshot.market_status =
                    market_status::parse_sharehub(&read("sharehub/market-status.json"));
                snapshot
            }),
        ),
    );
    commands.insert(
        "get_ipos".to_owned(),
        load_state(cdsc::parse(&read("cdsc/current-issues.html"), now)),
    );
    commands.insert(
        "get_dividends".to_owned(),
        load_state(dividends::parse(&read("sharehub/dividends.json"), now)),
    );
    commands.insert(
        "get_mutual_funds".to_owned(),
        load_state(mutual_funds::parse_sharehub(
            &read("sharehub/mutual-fund-nav.json"),
            now,
        )),
    );
    fund_history(commands, &read, now);
    commands.insert(
        "get_nepse_intraday".to_owned(),
        load_state(nepse_intraday::parse(
            &read("sharehub/nepse-intraday.json"),
            now,
        )),
    );
    record_crypto(commands, &read, now);
    record_notes(commands, now);
    record_forex(commands, &read, now);
    record_rashifal(commands, &read, now);
    record_jobs(commands, &read, now);
    record_games(commands, now);
    record_electricity(commands, &read);
    commands.insert(
        "get_stations".to_owned(),
        load_state(ratopati::parse_directory(&read("ratopati/radio.html"), now)),
    );
    commands.insert(
        "get_weather".to_owned(),
        load_state(weather(
            &read("open-meteo/forecast.json"),
            &read("open-meteo/air-quality.json"),
            now,
        )),
    );

    // Playing a station needs a live stream URL, and the showcase has no
    // network. The mini player is reached by a tap that resolves to nothing.
    insert(commands, "station_stream", &Value::Null);
}

fn weather(
    forecast: &str,
    air_quality: &str,
    now: DateTime<Utc>,
) -> sajilo_providers::Result<sajilo_api::weather::WeatherSnapshot> {
    let mut snapshot = open_meteo::parse_forecast(forecast, "kathmandu", now)?;
    snapshot.air_quality = open_meteo::parse_air_quality(air_quality);
    Ok(snapshot)
}

// --------------------------------------------------------------------- tools

/// The calculators arrive on their default inputs, which is the state a first
/// look at the screen should show anyway.
///
/// These are the one place the showcase cannot follow a visitor: converting a
/// number they type would mean a second implementation of the unit tables in
/// JavaScript, and a landing page quietly disagreeing with the product about
/// how many aana are in a ropani is worse than a panel that does not recompute.
fn tools(commands: &mut BTreeMap<String, Value>) {
    use sajilo_core::tools::land::{self, LandUnit};
    use sajilo_core::tools::units::{self, WeightUnit};
    use sajilo_core::tools::{interest, vat};

    let square_feet = land::convert(1.0, LandUnit::Ropani, LandUnit::SquareFeet);
    let hill = land::hill_area(square_feet);
    let terai = land::terai_area(square_feet);
    insert(
        commands,
        "land_breakdown",
        &json!({
            "hillCompact": hill.compact(),
            "teraiCompact": terai.compact(),
            "hill": hill,
            "terai": terai,
            "squareFeet": square_feet,
            "squareMetres": land::convert(square_feet, LandUnit::SquareFeet, LandUnit::SquareMetre),
        }),
    );
    insert(commands, "convert_land", &square_feet);
    insert(
        commands,
        "convert_weight",
        &units::convert(1.0, WeightUnit::Tola, WeightUnit::Gram),
    );
    insert(commands, "compute_vat", &vat::adding(1000.0, vat::VAT_RATE));
    insert(
        commands,
        "compute_interest",
        &interest::simple(100_000.0, 12.0, 1.0),
    );
}

/// Every number the recorded payloads contain, pre-grouped the South Asian way.
///
/// `group_number` is not a calculator — it is how every price, rate and index on
/// every screen is written, and lakh/crore grouping is not something `Intl` can
/// do. Reimplementing it in the stub would put a second copy of the rule on the
/// landing page; recording its answer for each number the app will actually be
/// handed keeps the one copy in `sajilo-core`.
fn grouped_numbers(commands: &mut BTreeMap<String, Value>) {
    use sajilo_core::tools::units;

    let mut numbers = Vec::new();
    for value in commands.values() {
        collect_numbers(value, &mut numbers);
    }

    for number in numbers {
        for digits in 0..=2_usize {
            insert(
                commands,
                &format!("group_number:{number}:{digits}"),
                &units::grouped_decimal(number, digits),
            );
        }
    }
}

fn collect_numbers(value: &Value, into: &mut Vec<f64>) {
    match value {
        Value::Number(number) => {
            if let Some(number) = number.as_f64() {
                into.push(number);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| collect_numbers(item, into)),
        Value::Object(fields) => fields
            .values()
            .for_each(|field| collect_numbers(field, into)),
        _ => {}
    }
}

// -------------------------------------------------------------------- system

/// The parts of the shell that ask the operating system a question. A browser
/// tab has no menu bar to start at login and no updater to check, so each one
/// records the quiet answer.
fn system(commands: &mut BTreeMap<String, Value>) {
    insert(commands, "is_first_run", &false);
    insert(commands, "updater_enabled", &false);
    insert(commands, "is_autostart_enabled", &false);
    insert(commands, "is_dock_icon_visible", &false);
    insert(commands, "notification_permission", &"unknown");
    insert(commands, "request_notification_permission", &"unknown");
    insert(commands, "pending_notifications", &Value::Array(vec![]));
    insert(
        commands,
        "get_notification_options",
        &sajilo_core::notify::NotificationOptions::default(),
    );
    insert(commands, "get_setting", &Value::Null);
    // A fresh install: the shell stores 1 2 3 on first run (see the desktop
    // `lib.rs`), so the site shows the digits a new user starts on.
    insert(commands, "get_setting:numeralStyle", &"latin");
}

/// The one fund whose NAV history is recorded; others answer nothing,
/// rather than borrowing its chart.
fn fund_history(
    commands: &mut BTreeMap<String, Value>,
    read: &dyn Fn(&str) -> String,
    now: DateTime<Utc>,
) {
    commands.insert(
        "get_fund_nav_history:NMBSBF".to_owned(),
        load_state(fund_nav_history::parse(
            "NMBSBF",
            Some(&read("sharesansar/nav-chart-1082-daily.json")),
            Some(&read("sharesansar/nav-chart-1082-weekly.json")),
            now,
        )),
    );
}

/// The Bazar charts' history: NRB forex pages and NepaliPatro's metal year,
/// plus today's NRB table.
fn record_forex(
    commands: &mut BTreeMap<String, Value>,
    read: &dyn Fn(&str) -> String,
    now: DateTime<Utc>,
) {
    commands.insert(
        "get_forex".to_owned(),
        load_state(nrb::parse(&read("nrb/rates.json"), now)),
    );
    // The forex chart: the same parser over two recorded pages of NRB
    // history. Every currency, since a visitor can open any row's chart.
    let history = nrb::parse_history(
        &[
            read("nrb/history-page-1.json"),
            read("nrb/history-page-2.json"),
        ],
        now,
    );
    commands.insert("get_forex_history".to_owned(), load_state(history));
    // Gold and silver's year chart, from the recorded NepaliPatro year.
    commands.insert(
        "get_metal_history".to_owned(),
        load_state(nepalipatro::parse_history(
            &read("nepalipatro/bullions-year.json"),
            now,
        )),
    );
}

/// Every rashifal span from its recorded Hamro Patro page. Daily answers both
/// `get_rashifal` and the period command, as it does in the app.
/// Every Jobs source from its recorded page, through the same parsers the app
/// ships, served as of the recording day. Lok Sewa's recording is the
/// central office over two pages, and Pokhara's from the year before.
/// The word game a couple of letters in: the first word from a fixed seed,
/// one letter found and one missed, both played by the engine.
fn record_games(commands: &mut BTreeMap<String, Value>, now: DateTime<Utc>) {
    use sajilo_core::config::Pack;
    use sajilo_core::config::words::WordsPack;
    use sajilo_core::games::shabda::{CONSONANTS, ShabdaState, letters_in};

    let words = WordsPack::active();
    let mut state = ShabdaState::default();
    state.next(&words.answers, 2083);
    let word = state.word.clone().expect("the words pack is never empty");
    let found = state.aksharas().first().map(|akshar| letters_in(akshar)[0]);
    let missed = CONSONANTS.iter().copied().find(|c| !state.has(*c));
    for letter in found.into_iter().chain(missed) {
        let _ = state.guess(letter);
    }
    insert(
        commands,
        "shabda_get",
        &sajilo_api::games::shabda_view(&state, words.clue(&word, false)),
    );
    insert(
        commands,
        "quiz_get",
        &sajilo_api::games::quiz_view(
            &sajilo_core::games::quiz::QuizState::default(),
            &sajilo_core::config::quiz::QuizPack::active(),
            false,
        ),
    );
    // A puzzle and a board in play, made by the engines from fixed seeds.
    use sajilo_core::games::{bagh_chal, sudoku};
    let sudoku_state = sudoku::SudokuState {
        game: Some(sudoku::SudokuGame::new(
            sudoku::SudokuLevel::Easy,
            2083,
            now,
        )),
        stats: sudoku::SudokuStats::default(),
    };
    insert(
        commands,
        "sudoku_get",
        &sajilo_api::games::sudoku_view(&sudoku_state),
    );
    let mut bagh =
        bagh_chal::BaghGame::new(bagh_chal::BaghPiece::Goat, bagh_chal::BaghLevel::Easy, 7);
    for to in [12, 6, 8] {
        bagh.play(None, to);
    }
    let bagh_state = bagh_chal::BaghState {
        game: Some(bagh),
        stats: bagh_chal::BaghStats::default(),
    };
    insert(
        commands,
        "bagh_get",
        &sajilo_api::games::bagh_view(&bagh_state),
    );
    // A game of काटाकुटी two moves in, the computer's answer by the engine.
    use sajilo_core::games::katakuti::{KataLevel, KataState};
    let mut kata = KataState::default();
    kata.start(KataLevel::Medium, 7);
    kata.play(4);
    insert(commands, "kata_get", &sajilo_api::games::kata_view(&kata));
    record_rps(commands);
    // साँप-सिँढी a few rolls in, the rolls a fixed sequence through the engine.
    use sajilo_core::games::saap_sidhi::SaapState;
    let mut saap = SaapState::default();
    let mut rolls = [3, 5, 4, 2, 6, 1].into_iter().cycle();
    let mut dice = move || rolls.next().unwrap_or(1);
    saap.start(&mut dice);
    for _ in 0..3 {
        saap.play(&mut dice);
    }
    insert(
        commands,
        "saap_get",
        &sajilo_api::games::saap_view(&saap, Vec::new()),
    );
    // चुङ्गी as a first-time player sees it: no record yet, today's seed.
    let day = now
        .date_naive()
        .signed_duration_since(chrono::NaiveDate::default())
        .num_days();
    insert(
        commands,
        "chungi_get",
        &sajilo_api::games::chungi_view(
            &sajilo_core::games::chungi::ChungiStats::default(),
            day,
            false,
        ),
    );
    // झन्डी बुर्जा a few rolls in, the dice a fixed sequence through the engine.
    use sajilo_core::games::jhandi_burja::JhandiState;
    let mut jhandi = JhandiState::default();
    let mut faces = [1, 1, 3, 4, 1, 6, 2, 5, 5, 3, 2, 6].into_iter().cycle();
    let mut die = move || faces.next().unwrap_or(1);
    for bets in [[10, 5, 0, 0, 0, 0], [5, 0, 0, 0, 10, 0]] {
        let _ = jhandi.roll(bets, &mut die);
    }
    insert(
        commands,
        "jhandi_get",
        &sajilo_api::games::jhandi_view(&jhandi),
    );
}

/// Rock Paper Scissors a few throws in, the computer's hands by the engine.
fn record_rps(commands: &mut BTreeMap<String, Value>) {
    use sajilo_core::games::rps::{RpsHand, RpsLevel, RpsState};
    let mut rps = RpsState::default();
    rps.start(RpsLevel::Medium, 7);
    for hand in [RpsHand::Rock, RpsHand::Paper] {
        rps.throw(hand);
    }
    insert(commands, "rps_get", &sajilo_api::games::rps_view(&rps));
}

fn record_jobs(
    commands: &mut BTreeMap<String, Value>,
    read: &dyn Fn(&str) -> String,
    now: DateTime<Utc>,
) {
    use sajilo_api::jobs::{JobSource, JobSourceInfo};
    use sajilo_providers::jobs::{giwms, psc, public, sites};

    let today = sajilo_core::calendar::bikram_sambat::nepali_date_from(now.date_naive())
        .expect("the recording day is in the BS table");
    insert(commands, "job_sources", &JobSourceInfo::catalog());
    for source in JobSource::ALL {
        let parsed = match source {
            JobSource::Psc => [
                "psc/advertisement-1-0.json",
                "psc/advertisement-1-1.json",
                "psc/advertisement-4-0-2082.json",
            ]
            .into_iter()
            .map(|file| psc::parse_advertisements(&read(file)).map(|page| page.vacancies))
            .collect::<Result<Vec<_>, _>>()
            .map(|pages| psc::finish(pages.concat())),
            JobSource::Tsc => giwms::parse(&read("giwms/tsc.html"), source),
            JobSource::PpscKoshi => giwms::parse(&read("giwms/ppsc-koshi.html"), source),
            JobSource::PpscMadhesh => giwms::parse(&read("giwms/ppsc-madhesh.html"), source),
            JobSource::PpscBagmati => giwms::parse(&read("giwms/ppsc-bagmati.html"), source),
            JobSource::PpscKarnali => giwms::parse(&read("giwms/ppsc-karnali.html"), source),
            JobSource::PpscGandaki => sites::parse(&read("ppsc/gandaki.html"), source),
            JobSource::PpscLumbini => sites::parse(&read("ppsc/lumbini.html"), source),
            JobSource::PpscSudurpashchim => sites::parse(&read("ppsc/sudurpashchim.html"), source),
            JobSource::NepalPolice => sites::parse(&read("security/police.html"), source),
            JobSource::Apf => sites::parse(&read("security/apf.html"), source),
            JobSource::Nrb => public::parse(&read("public/nrb.html"), source),
            JobSource::NepalBank => public::parse(&read("public/nepal-bank.html"), source),
            JobSource::Rbb => public::parse(&read("public/rbb.html"), source),
            JobSource::Tusc => public::parse(&read("public/tusc.html"), source),
        };
        let served = parsed.map(|vacancies| {
            vacancies
                .into_iter()
                .map(|vacancy| vacancy.served(today, false))
                .collect::<Vec<_>>()
        });
        // Keyed as the app names the source on the wire: `ppscMadhesh`.
        let wire = serde_json::to_value(source).expect("a source serialises");
        let name = wire.as_str().expect("a source is a string");
        commands.insert(format!("get_jobs:{name}"), load_state(served));
    }
}

/// A visitor has no NEA account, so the bill shows as not set up; picking an
/// office in its setup lists NEA's real offices, from the recorded form.
fn record_electricity(commands: &mut BTreeMap<String, Value>, read: &dyn Fn(&str) -> String) {
    commands.insert(
        "get_electricity".to_owned(),
        json!({ "status": "unavailable" }),
    );
    commands.insert("get_nea_account".to_owned(), Value::Null);
    commands.insert("get_internet".to_owned(), json!([]));
    commands.insert("get_worldlink_accounts".to_owned(), json!([]));
    commands.insert(
        "get_boid_report".to_owned(),
        json!({ "status": "unavailable" }),
    );
    commands.insert("get_boid_accounts".to_owned(), json!([]));
    commands.insert(
        "nea_offices".to_owned(),
        load_state(sajilo_providers::nea::parse_offices(&read("nea/form.html"))),
    );
}

fn record_rashifal(
    commands: &mut BTreeMap<String, Value>,
    read: &dyn Fn(&str) -> String,
    now: DateTime<Utc>,
) {
    use sajilo_api::rashifal::RashifalPeriod;
    for (period, file, key) in [
        (RashifalPeriod::Daily, "hamropatro/rashifal.html", "daily"),
        (
            RashifalPeriod::Weekly,
            "hamropatro/rashifal-weekly.html",
            "weekly",
        ),
        (
            RashifalPeriod::Monthly,
            "hamropatro/rashifal-monthly.html",
            "monthly",
        ),
        (
            RashifalPeriod::Yearly,
            "hamropatro/rashifal-yearly.html",
            "yearly",
        ),
    ] {
        let state = load_state(hamropatro::parse_period(&read(file), period, now));
        if period == RashifalPeriod::Daily {
            commands.insert("get_rashifal".to_owned(), state.clone());
        }
        commands.insert(format!("get_rashifal_period:{key}"), state);
    }
}
