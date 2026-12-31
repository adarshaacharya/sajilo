//! Which tabs are on the tab bar, which are under More and which are hidden,
//! and what moving one does to the others.
//!
//! The app's own pages work this out in `shared/lib/tab-arrange.ts`, for a
//! tab dragged by hand; this is the same for one moved by asking. Both are
//! held to `fixtures/tabs.json`.

/// Tabs on the bar after Today, at most.
pub const MOST_ON_BAR: usize = 5;

/// Every tab but Today, by its route and the setting that hides it, in the
/// order the app lists them.
pub const TABS: [(&str, &str); 13] = [
    ("/news", "newsEnabled"),
    ("/bazar", "bazarEnabled"),
    ("/rashifal", "rashifalEnabled"),
    ("/radio", "radioEnabled"),
    ("/directory", "directoryEnabled"),
    ("/tools", "toolsEnabled"),
    ("/focus", "focusEnabled"),
    ("/notes", "notesEnabled"),
    ("/keeper", "keeperEnabled"),
    ("/jobs", "jobsEnabled"),
    ("/bills", "billsEnabled"),
    ("/games", "gamesEnabled"),
    ("/links", "linksEnabled"),
];

pub const DEFAULT_BAR: [&str; MOST_ON_BAR] = ["/bazar", "/news", "/focus", "/rashifal", "/games"];

/// Earlier default bars. One saved word for word was never really chosen, so
/// it moves with the default, unless More has an order: then someone moved a
/// tab, and came to an old bar by themselves.
const OLD_DEFAULT_BARS: [[&str; MOST_ON_BAR]; 2] = [
    ["/bazar", "/news", "/focus", "/rashifal", "/notes"],
    ["/bazar", "/news", "/focus", "/rashifal", "/tools"],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Bar,
    More,
    Hidden,
}

/// The routes in each place, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tabs {
    pub bar: Vec<String>,
    pub more: Vec<String>,
    pub hidden: Vec<String>,
}

impl Tabs {
    /// Where every tab is, by what was saved. The bar takes the first
    /// [`MOST_ON_BAR`] of `bar`; a More with one tab in it would be a press
    /// for nothing, so that one goes on the bar too.
    pub fn arranged(
        bar: Option<Vec<String>>,
        more_order: &[String],
        hidden: impl Fn(&str) -> bool,
    ) -> Self {
        let saved = bar
            .filter(|bar| !more_order.is_empty() || !OLD_DEFAULT_BARS.iter().any(|old| bar == old))
            .unwrap_or_else(|| DEFAULT_BAR.map(str::to_owned).to_vec());
        let (off, on): (Vec<&str>, Vec<&str>) = TABS
            .iter()
            .map(|(route, _)| *route)
            .partition(|route| hidden(route));
        let mut chosen: Vec<&str> = Vec::new();
        for route in &saved {
            if let Some(route) = on.iter().find(|on| *on == route)
                && chosen.len() < MOST_ON_BAR
            {
                chosen.push(route);
            }
        }
        let mut rest: Vec<&str> = on
            .iter()
            .copied()
            .filter(|route| !chosen.contains(route))
            .collect();
        // Stable, so those not yet arranged keep their usual order at the end.
        rest.sort_by_key(|route| {
            more_order
                .iter()
                .position(|listed| listed == route)
                .unwrap_or(usize::MAX)
        });
        if rest.len() <= 1 {
            chosen.append(&mut rest);
        }
        let owned = |routes: Vec<&str>| routes.into_iter().map(str::to_owned).collect();
        Self {
            bar: owned(chosen),
            more: owned(rest),
            hidden: owned(off),
        }
    }

    pub fn group_of(&self, route: &str) -> Option<Group> {
        [
            (Group::Bar, &self.bar),
            (Group::More, &self.more),
            (Group::Hidden, &self.hidden),
        ]
        .into_iter()
        .find(|(_, routes)| routes.iter().any(|listed| listed == route))
        .map(|(group, _)| group)
    }

    /// With `route` at the end of `group`. On a full bar it takes the last
    /// place, and the tab that was there goes to the top of More. `None` when
    /// it is there already, or wouldn't stay: alone under More, it would be
    /// drawn on the bar.
    pub fn with(&self, route: &str, group: Group) -> Option<Self> {
        if self.group_of(route)? == group {
            return None;
        }
        let mut next = self.clone();
        for routes in [&mut next.bar, &mut next.more, &mut next.hidden] {
            routes.retain(|listed| listed != route);
        }
        match group {
            Group::Bar => {
                let at = next.bar.len().min(MOST_ON_BAR - 1);
                next.bar.insert(at, route.to_owned());
                let past = next.bar.split_off(next.bar.len().min(MOST_ON_BAR));
                next.more.splice(0..0, past);
            }
            Group::More => next.more.push(route.to_owned()),
            Group::Hidden => next.hidden.push(route.to_owned()),
        }
        let drawn = Self::arranged(Some(next.bar), &next.more, |route| {
            next.hidden.iter().any(|hidden| hidden == route)
        });
        (drawn.group_of(route) == Some(group)).then_some(drawn)
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Shared {
        tabs: Vec<(String, String)>,
        default_bar: Vec<String>,
        cases: Vec<Case>,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Case {
        what: String,
        tab_bar: Vec<String>,
        more_order: Vec<String>,
        hidden: Vec<String>,
        moved: (String, String),
        gives: Option<Placed>,
    }

    #[derive(Deserialize)]
    struct Placed {
        bar: Vec<String>,
        more: Vec<String>,
        hidden: Vec<String>,
    }

    #[test]
    fn a_tab_is_moved_as_the_pages_move_it() {
        let shared: Shared =
            serde_json::from_str(include_str!("../../../fixtures/tabs.json")).unwrap();
        let tabs = TABS.map(|(route, key)| (route.to_owned(), key.to_owned()));
        assert_eq!(shared.tabs, tabs);
        assert_eq!(shared.default_bar, DEFAULT_BAR);
        for case in shared.cases {
            let tabs = Tabs::arranged(Some(case.tab_bar), &case.more_order, |route| {
                case.hidden.iter().any(|hidden| hidden == route)
            });
            let group = match case.moved.1.as_str() {
                "bar" => Group::Bar,
                "more" => Group::More,
                _ => Group::Hidden,
            };
            let expected = case.gives.map(|placed| Tabs {
                bar: placed.bar,
                more: placed.more,
                hidden: placed.hidden,
            });
            assert_eq!(tabs.with(&case.moved.0, group), expected, "{}", case.what);
        }
    }
}
