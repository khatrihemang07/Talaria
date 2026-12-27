//! What Claude's models cost, to estimate a run before it has said its bill, and one that never
//! will. In dollars per million tokens, as of 2026-12. A model that is not here has no price:
//! nothing is guessed.

/// The tokens of one message.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Counts {
    /// Read at the full price.
    pub input: u64,
    pub cache_read: u64,
    /// Written to the cache for five minutes, and for an hour.
    pub write_short: u64,
    pub write_long: u64,
    pub output: u64,
}

struct Price {
    input: f64,
    output: f64,
    cache_read: f64,
    write_short: f64,
    write_long: f64,
    /// A message that reads more than this many tokens in all costs so many times as much.
    long: Option<(u64, f64)>,
}

const fn price(input: f64, output: f64, cache_read: f64, write: (f64, f64)) -> Price {
    Price {
        input,
        output,
        cache_read,
        write_short: write.0,
        write_long: write.1,
        long: None,
    }
}

const SONNET: Price = price(2.0, 10.0, 0.10, (2.5, 4.0));
const OPUS: Price = price(4.0, 20.0, 0.20, (5.0, 8.0));
const FABLE: Price = price(8.0, 40.0, 0.20, (10.0, 16.0));
const HAIKU: Price = Price {
    long: Some((100_000, 5.0)),
    ..price(0.10, 0.50, 0.01, (0.125, 0.20))
};

/// The model without the date or the `[..]` it may be named with.
fn family(model: &str) -> &str {
    let model = model.split('[').next().unwrap_or(model);
    match model.rsplit_once('-') {
        Some((name, date)) if date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => model,
    }
}

/// What a message of this model cost, if its price is known.
pub(crate) fn usd(model: &str, counts: Counts) -> Option<f64> {
    let price = match family(model) {
        "claude-sonnet-5-6" | "claude-sonnet-5-5" => SONNET,
        "claude-opus-5-6" | "claude-opus-5-5" => OPUS,
        "claude-fable-5-2" => FABLE,
        "claude-haiku-5-5" => HAIKU,
        _ => return None,
    };
    let read = counts.input + counts.cache_read + counts.write_short + counts.write_long;
    let times = match price.long {
        Some((over, times)) if read > over => times,
        _ => 1.0,
    };
    // No count of tokens comes near what a float cannot hold exactly.
    #[allow(clippy::cast_precision_loss)]
    let cost = |tokens: u64, per_million: f64| tokens as f64 * per_million / 1_000_000.0;
    Some(
        times
            * (cost(counts.input, price.input)
                + cost(counts.cache_read, price.cache_read)
                + cost(counts.write_short, price.write_short)
                + cost(counts.write_long, price.write_long)
                + cost(counts.output, price.output)),
    )
}
