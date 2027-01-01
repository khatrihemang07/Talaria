//! Made-up guesses for the categories of Transactions' invented shops, by a word of each name.

use serde_json::{Value, json};
use talaria_core::AiRequest;

/// A word of a shop's name, and the category it is taken for. The rest are unsure.
const WORDS: [(&str, &str); 5] = [
    ("enterprise", "shopping"),
    ("traders", "food.groceries"),
    ("store", "food.groceries"),
    ("agencies", "home"),
    ("services", "bills"),
];

fn guess(name: &str) -> (&'static str, &'static str) {
    let name = name.to_lowercase();
    WORDS
        .iter()
        .find(|(word, _)| name.contains(word))
        .map_or(("unsure", "low"), |(_, category)| (category, "high"))
}

/// The answer to a request of Transactions, or none where it is another's.
pub(crate) fn answer(request: &AiRequest) -> Option<Value> {
    if request.purpose != "categories" {
        return None;
    }
    let (_, list) = request.prompt.split_once("\nSHOPS\n")?;
    let shops: Vec<Value> = list
        .lines()
        .map_while(|line| line.split_once(": "))
        .filter_map(|(n, name)| {
            let (category, confidence) = guess(name);
            let n: u32 = n.parse().ok()?;
            Some(json!({"n": n, "category": category, "confidence": confidence}))
        })
        .collect();
    Some(json!({ "shops": shops }))
}
