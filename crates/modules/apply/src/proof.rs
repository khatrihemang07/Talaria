//! What shows that an application went through: a sentence that is new since the last click, on
//! any page written down after it. What the site asks for next, such as verifying an address,
//! takes nothing back.

use crate::guard;
use crate::posting;
use crate::run::squash;
use crate::store::{Job, Record};

/// The sentence, as written, that shows the last click sent the application.
pub(crate) fn after_the_click(job: &Job, record: &Record) -> Option<String> {
    if !record.clicked || record.answered() == 0 {
        return None;
    }
    if let Some(sentence) = record.new_confirmations_written().first() {
        return Some((*sentence).to_string());
    }
    // "You have already applied" says it too, of this attempt's click and on the posting's own
    // page: the one the click was made on, or one the job is known by.
    if record.click_attempt != record.attempts {
        return None;
    }
    let (earlier, since) = record.at_the_click();
    let own: Vec<String> = [job.link.as_str(), job.address.as_str()]
        .into_iter()
        .chain(job.reached.iter().map(String::as_str))
        .chain(earlier.last().map(|(_, page)| page.address.as_str()))
        .map(posting::address)
        .collect();
    since
        .iter()
        .filter(|(_, page)| own.contains(&posting::address(&page.address)))
        .flat_map(|(_, page)| guard::applied_already(&page.text))
        .find(|sentence| {
            let said = squash(sentence);
            !earlier.iter().any(|(_, p)| squash(&p.text).contains(&said))
        })
        .map(str::to_owned)
}
