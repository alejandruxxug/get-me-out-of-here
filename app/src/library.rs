//! What ships with the app: the steps for each country, and where to look for opportunities.

use crate::data::FindKind;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Clone, Serialize, Deserialize)]
pub struct Pathways {
    /// The day the steps were last read on the official pages.
    pub checked: String,
    pub countries: Vec<Country>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Country {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    pub routes: Vec<Route>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Route {
    pub id: String,
    pub name: String,
    /// Who it is for.
    #[serde(default, rename = "for")]
    pub who: String,
    #[serde(default)]
    pub leads_to: String,
    #[serde(default)]
    pub watch_out: String,
    pub steps: Vec<Step>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Step {
    /// What `Data::steps_done` keeps.
    pub id: String,
    pub title: String,
    /// The step in plain words.
    #[serde(default)]
    pub plain: String,
    #[serde(default)]
    pub documents: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// The official page it comes from.
    #[serde(default)]
    pub source: String,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Source {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub country: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub checked: String,
}

/// A degree somebody from abroad can apply to, as its official page described it that day.
#[derive(Clone, Serialize, Deserialize)]
pub struct Degree {
    pub name: String,
    #[serde(default)]
    pub unit: String,
    /// Like "NY".
    #[serde(default)]
    pub state: String,
    pub level: FindKind,
    /// Who can apply.
    #[serde(default)]
    pub who: String,
    #[serde(default)]
    pub money: String,
    #[serde(default)]
    pub length: String,
    #[serde(default)]
    pub deadline: String,
    #[serde(default)]
    pub tests: String,
    #[serde(default)]
    pub fee: String,
    #[serde(default)]
    pub catch: String,
    /// The office's address, never one person's.
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub apply: String,
    pub source: String,
    pub checked: String,
}

static DEGREES: LazyLock<Vec<Degree>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../assets/degrees.json")).expect("degrees.json is valid")
});

pub fn degrees() -> &'static [Degree] {
    &DEGREES
}

static PATHWAYS: LazyLock<Pathways> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../assets/pathways.json")).expect("pathways.json is valid")
});

static SOURCES: LazyLock<Vec<Source>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../assets/sources.json")).expect("sources.json is valid")
});

pub fn pathways() -> &'static Pathways {
    &PATHWAYS
}

pub fn sources() -> &'static [Source] {
    &SOURCES
}

impl Pathways {
    pub fn country(&self, code: &str) -> Option<&Country> {
        self.countries
            .iter()
            .find(|c| c.code.eq_ignore_ascii_case(code.trim()))
    }

    pub fn step(&self, id: &str) -> Option<&Step> {
        let mut routes = self.countries.iter().flat_map(|c| &c.routes);
        routes.find_map(|r| r.steps.iter().find(|s| s.id == id))
    }
}

pub fn country(code: &str) -> Option<&'static Country> {
    pathways().country(code)
}

pub fn step(id: &str) -> Option<&'static Step> {
    pathways().step(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_files_are_valid_and_ids_are_unique() {
        let mut seen = HashSet::new();
        let countries = &pathways().countries;
        assert!(countries.iter().all(|c| seen.insert(&c.code)));
        let steps = countries
            .iter()
            .flat_map(|c| &c.routes)
            .flat_map(|r| &r.steps);
        for step in steps {
            assert!(seen.insert(&step.id), "two steps have the id {}", step.id);
        }
        assert!(sources().iter().all(|s| s.url.starts_with("https://")));
        for degree in degrees() {
            let (name, page) = (&degree.name, &degree.source);
            assert!(page.starts_with("https://"), "{name}: {page}");
            let page = &degree.apply;
            assert!(page.is_empty() || page.starts_with("https://"), "{name}");
            let email = &degree.email;
            assert!(
                email.is_empty() || crate::data::address(email).is_some(),
                "{name}: {email}"
            );
            assert!(
                degree.checked.parse::<chrono::NaiveDate>().is_ok(),
                "{name}"
            );
        }
    }
}
