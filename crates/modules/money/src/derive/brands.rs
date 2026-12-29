//! Well-known brands, banks and lenders, from `brands.toml`.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

pub(super) const CARD_BILL: &str = "Card bill";
pub(super) const UPI_LITE: &str = "UPI Lite";
pub(super) const CARD_EMI: &str = "Card EMI";

/// The entry of this name.
pub(super) fn named(name: &str) -> Option<&'static Brand> {
    brands().iter().find(|brand| brand.name == name)
}

#[derive(Debug)]
pub(super) struct Brand {
    pub name: String,
    pub category: String,
    /// The payee's key.
    pub key: String,
    begins: Vec<String>,
}

impl Brand {
    pub(super) fn lender(&self) -> bool {
        self.category == "loans"
    }

    /// Shows as a bank, and money from it is no refund: a lender, or a name for a card bill,
    /// a card instalment or a top-up, which are no shops.
    pub(super) fn bank(&self) -> bool {
        self.lender() || [CARD_BILL, CARD_EMI, UPI_LITE].contains(&self.name.as_str())
    }
}

fn brands() -> &'static [Brand] {
    static BRANDS: OnceLock<Vec<Brand>> = OnceLock::new();
    BRANDS.get_or_init(|| {
        type Raw = BTreeMap<String, BTreeMap<String, Vec<String>>>;
        let raw: Raw = toml::from_str(include_str!("brands.toml")).unwrap_or_default();
        let mut all = Vec::new();
        for (category, list) in raw {
            for (name, begins) in list {
                all.push(Brand {
                    key: format!("brand:{}", super::text::norm(&name)),
                    name,
                    category: category.clone(),
                    begins,
                });
            }
        }
        all
    })
}

/// Below this an alias must be a whole word of a UPI ID.
const SURE: usize = 5;

/// One thing a brand's printed name or UPI ID begins with.
struct Alias {
    text: String,
    /// It must be the whole name.
    whole: bool,
    brand: &'static Brand,
}

/// Aliases by first letter, longest first, for names and for UPI IDs (which print no spaces).
fn aliases(upi: bool) -> &'static HashMap<char, Vec<Alias>> {
    static ALIASES: [OnceLock<HashMap<char, Vec<Alias>>>; 2] = [OnceLock::new(), OnceLock::new()];
    ALIASES[usize::from(upi)].get_or_init(|| {
        let mut all: HashMap<char, Vec<Alias>> = HashMap::new();
        for brand in brands() {
            for begin in &brand.begins {
                let whole = begin.starts_with('=');
                let text = begin.trim_start_matches('=');
                let text = if upi {
                    text.replace(' ', "")
                } else {
                    text.to_owned()
                };
                if let Some(first) = text.chars().next().filter(|_| !(upi && whole)) {
                    all.entry(first)
                        .or_default()
                        .push(Alias { text, whole, brand });
                }
            }
        }
        for list in all.values_mut() {
            list.sort_by_key(|alias| std::cmp::Reverse(alias.text.len()));
        }
        all
    })
}

/// The brand a lower-cased name or UPI ID begins with: the longest wins.
pub(super) fn find(text: &str, upi: bool) -> Option<&'static Brand> {
    let list = aliases(upi).get(&text.chars().next()?)?;
    let fits = |alias: &&Alias| {
        text.strip_prefix(alias.text.as_str()).is_some_and(|rest| {
            let word_ends = rest.chars().next().is_none_or(|c| !c.is_alphanumeric());
            if alias.whole {
                rest.is_empty()
            } else {
                word_ends || (upi && alias.text.len() >= SURE)
            }
        })
    };
    list.iter().find(fits).map(|alias| alias.brand)
}

/// The brand a UPI ID begins with, or names behind its gateway.
pub(super) fn in_id(id: &str) -> Option<&'static Brand> {
    find(id, true).or_else(|| super::text::behind_gateway(id)?.find_map(|part| find(part, true)))
}

/// A lender named anywhere in a row, for its interest and charges.
pub(super) fn lender_in(text: &str) -> Option<&'static Brand> {
    let text = super::text::spaced(text);
    brands().iter().filter(|b| b.lender()).find(|brand| {
        brand
            .begins
            .iter()
            .any(|alias| !alias.starts_with('=') && text.contains(&format!(" {alias}")))
    })
}
