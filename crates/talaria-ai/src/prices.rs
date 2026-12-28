//! What models cost, in dollars per million tokens, for a run whose tool did not say. A model that
//! is not here has no price: nothing is guessed.
//!
//! The figures are Command Code's table, read on 2026-12-29 from
//! <https://commandcode.ai/docs/resources/pricing-limits>, which carries the services' own prices,
//! for Claude and `OpenAI`'s models too. Cache writes cost the input price where it names none.

use std::time::{SystemTime, UNIX_EPOCH};

/// The tokens of one message, or of a whole run.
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

/// Input, output, cache read and cache write.
type Rates = [f64; 4];

const FREE: Rates = [0.0; 4];

const MODELS: &[(&str, Rates)] = &[
    ("tencent/hy4.1-flash", [0.07, 0.281, 0.003, 0.07]),
    ("tencent/hy4-flash", [0.07, 0.281, 0.003, 0.07]),
    ("tencent/hy4", [0.834, 2.501, 0.042, 0.834]),
    ("tencent/hy4-preview", [0.834, 2.501, 0.042, 0.834]),
    ("tencent/hy3-paid", [0.14, 0.58, 0.035, 0.14]),
    ("moonshotai/kimi-k3.2-flash", [0.3, 1.2, 0.006, 0.3]),
    ("moonshotai/kimi-k3.1-pro", [2.0, 10.0, 0.2, 2.0]),
    ("moonshotai/kimi-k3", [3.0, 15.0, 0.3, 3.0]),
    ("moonshotai/kimi-k2.7-code", [0.95, 4.0, 0.19, 0.95]),
    ("moonshotai/kimi-k2.7-code-highspeed", [1.9, 8.0, 0.38, 1.9]),
    ("moonshotai/kimi-k2.5", [0.6, 3.0, 0.1, 0.6]),
    ("z-ai/glm-5.3-flash", [0.15, 0.5, 0.03, 0.15]),
    ("z-ai/glm-5.3-flashx", [0.37, 1.25, 0.075, 0.37]),
    ("zai-org/glm-5.4", [1.4, 4.4, 0.26, 1.4]),
    ("zai-org/glm-5.3", [1.4, 4.4, 0.26, 1.4]),
    ("zai-org/glm-5.2", [1.4, 4.4, 0.26, 1.4]),
    ("zai-org/glm-5.2-fast", [3.0, 10.25, 0.5, 3.0]),
    ("zai-org/glm-5.1", [1.4, 4.4, 0.26, 1.4]),
    ("zai-org/glm-5", [1.0, 3.2, 0.2, 1.0]),
    ("minimax/minimax-m4", [0.8, 3.1, 0.05, 0.8]),
    ("minimax/minimax-m3.1-flash", [0.15, 0.6, 0.015, 0.15]),
    ("minimaxai/minimax-m3", [0.3, 1.2, 0.06, 0.3]),
    ("minimaxai/minimax-m2.7", [0.3, 1.2, 0.06, 0.3]),
    ("ornith/ornith-1.5-122b", [0.16, 0.64, 0.02, 0.16]),
    ("minimaxai/minimax-m2.5", [0.3, 1.2, 0.03, 0.3]),
    ("deepseek/deepseek-v4-pro", [0.66, 1.98, 0.022, 0.66]),
    ("deepseek/deepseek-v4-flash", [0.15, 0.6, 0.003, 0.15]),
    (
        "deepseek/deepseek-v4-flash-vision-exp",
        [0.15, 0.6, 0.003, 0.15],
    ),
    ("deepseek/deepseek-v4-flash-fast", [0.28, 0.56, 0.07, 0.28]),
    ("deepseek/deepseek-v4.1-flash", [0.15, 0.6, 0.003, 0.15]),
    (
        "deepseek/deepseek-v4.1-flash-fast",
        [0.16, 0.58, 0.016, 0.16],
    ),
    (
        "deepseek/deepseek-v4.1-flash-ultrafast",
        [0.375, 1.5, 0.0075, 0.375],
    ),
    ("qwen/qwen4-max", [1.5, 4.5, 0.075, 1.875]),
    ("qwen/qwen3.8-omni-flash", [0.15, 0.47, 0.016, 0.15]),
    ("qwen/qwen3.8-max-prime", [4.0, 12.0, 0.5, 5.0]),
    ("qwen/qwen3.8-max-0902", [2.0, 6.0, 0.25, 2.0]),
    ("qwen/qwen3.8-max", [2.0, 6.0, 0.25, 2.5]),
    ("qwen/qwen3.8-27b", [0.4, 3.0, 0.04, 0.4]),
    ("qwen/qwen3.6-max-preview", [1.3, 7.8, 0.26, 1.63]),
    ("qwen/qwen3.6-plus", [0.5, 3.0, 0.1, 0.5]),
    ("qwen/qwen3.7-max", [2.5, 7.5, 0.5, 3.13]),
    ("qwen/qwen3.7-plus", [0.4, 1.6, 0.08, 0.5]),
    ("qwen/qwen3.8-flash", [0.16, 0.47, 0.016, 0.16]),
    ("qwen/qwen3.7-flash", [0.03, 0.13, 0.006, 0.038]),
    ("meituan/longcat-2.0", [0.3, 1.2, 0.006, 0.3]),
    ("inclusionai/ling-3.1-flash", [0.3, 0.9, 0.06, 0.3]),
    ("inclusionai/ling-3.1-flash-1019", [0.3, 0.9, 0.06, 0.3]),
    ("stepfun/step-5", [1.0, 2.7, 0.1, 1.0]),
    ("stepfun/step-3.7-flash", [0.2, 1.15, 0.04, 0.2]),
    ("stepfun/step-3.5-flash", [0.09, 0.3, 0.02, 0.09]),
    ("xiaomi/mimo-v2.6-pro", [0.435, 0.87, 0.0036, 0.435]),
    ("xiaomi/mimo-v2.6-pro-ultraspeed", [4.35, 8.7, 0.036, 4.35]),
    ("xiaomi/mimo-v2.6-flash", [0.14, 0.28, 0.0028, 0.14]),
    ("nvidia/nemotron-3-ultra-550b-a55b", [0.6, 2.4, 0.12, 0.6]),
    ("nvidia/nemotron-3.5-super-vl", [0.2, 0.5, 0.04, 0.2]),
    ("thinkingmachines/inkling-2-small", [0.3, 1.0, 0.03, 0.3]),
    (
        "thinkingmachines/inkling-2-mini",
        [0.075, 0.3, 0.015, 0.075],
    ),
    ("thinkingmachines/inkling", [1.0, 4.05, 0.17, 1.0]),
    ("thinkingmachines/inkling-small", [0.5, 1.2, 0.1, 0.5]),
    ("claude-fable-5-2", [8.0, 40.0, 0.2, 10.0]),
    ("claude-fable-5-1", [10.0, 50.0, 0.25, 12.5]),
    ("claude-fable-5", [10.0, 50.0, 1.0, 12.5]),
    ("claude-opus-5-6", [4.0, 20.0, 0.2, 5.0]),
    ("claude-opus-5-5", [4.0, 20.0, 0.2, 5.0]),
    ("claude-opus-5", [5.0, 25.0, 0.5, 6.25]),
    ("claude-opus-4-8", [5.0, 25.0, 0.5, 6.25]),
    ("claude-opus-4-7", [5.0, 25.0, 0.5, 6.25]),
    ("claude-sonnet-5-6", [2.0, 10.0, 0.1, 2.5]),
    ("claude-sonnet-5-5", [2.0, 10.0, 0.1, 2.5]),
    ("claude-sonnet-5", [2.0, 10.0, 0.2, 2.5]),
    ("claude-sonnet-4-6", [3.0, 15.0, 0.3, 3.75]),
    ("claude-haiku-5-5", [0.1, 0.5, 0.01, 0.125]),
    ("claude-haiku-4-5", [1.0, 5.0, 0.1, 1.25]),
    ("gpt-5.6-sol", [5.0, 30.0, 0.5, 6.25]),
    ("gpt-5.6-terra", [2.0, 12.0, 0.2, 2.5]),
    ("gpt-5.6-luna", [0.2, 1.2, 0.02, 0.25]),
    ("gpt-5.5", [5.0, 30.0, 0.5, 0.0]),
    ("gpt-6.3-astra", [8.0, 40.0, 0.4, 10.0]),
    ("gpt-6.2-astra", [8.0, 40.0, 0.4, 10.0]),
    ("gpt-6.2-sol", [2.0, 10.0, 0.1, 2.5]),
    ("gpt-6-astra", [10.0, 50.0, 1.0, 12.5]),
    ("gpt-6.1-sol", [2.0, 10.0, 0.1, 2.5]),
    ("gpt-6.1-terra", [1.0, 5.0, 0.05, 1.25]),
    ("gpt-6-sol", [2.0, 10.0, 0.2, 2.5]),
    ("gpt-6-luna", [0.1, 0.5, 0.01, 0.125]),
    ("gpt-5.4", [2.5, 15.0, 0.25, 0.0]),
    ("gpt-5.4-mini", [0.75, 4.5, 0.075, 0.0]),
    ("gpt-5.3-codex", [2.0, 8.0, 0.5, 0.0]),
    ("google/gemini-helium", [1.5, 7.5, 0.075, 1.5]),
    ("google/gemini-4-carbon", [2.0, 10.0, 0.1, 2.0]),
    ("google/gemini-4-argon", [2.0, 10.0, 0.1, 2.0]),
    ("google/gemini-4-neon", [3.0, 15.0, 0.15, 3.0]),
    ("google/gemini-3.8-flash", [1.5, 7.5, 0.15, 1.5]),
    ("google/gemini-3.7-flash", [1.5, 7.5, 0.15, 0.08334]),
    ("google/gemini-3.6-flash", [1.5, 7.5, 0.15, 1.5]),
    ("google/gemini-3.5-flash", [1.5, 9.0, 0.15, 1.5]),
    ("google/gemini-3.5-flash-lite", [0.3, 2.5, 0.03, 0.3]),
    ("google/gemini-3.1-flash-lite", [0.25, 1.5, 0.03, 0.25]),
    ("sakana/fugu-ultra", [5.0, 30.0, 0.5, 5.0]),
    ("meta/muse-spark-1.1", [1.25, 4.25, 0.15, 1.25]),
    ("meta/muse-spark-1.2", [1.25, 4.25, 0.15, 1.25]),
    ("meta/muse-spark-1.3", [1.25, 4.25, 0.15, 1.25]),
    ("meta/muse-spark-open", [1.25, 4.25, 0.15, 1.25]),
    ("meta/muse-wonder-1.0", [4.0, 20.0, 0.2, 4.0]),
    ("meta/muse-ember", [0.1, 0.5, 0.004, 0.1]),
    ("meta/muse-ember-1.1", [0.07, 0.35, 0.002, 0.07]),
    ("xai/grok-4.5", [2.0, 6.0, 0.5, 2.0]),
    ("xai/grok-4.6", [2.0, 6.0, 0.5, 2.0]),
    ("xai/grok-4.7", [2.0, 6.0, 0.5, 2.0]),
    ("mistral/mistral-large-4", [1.36, 4.18, 0.14, 1.36]),
    ("mistral/mistral-5-flash", [0.21, 0.6, 0.025, 0.21]),
    ("mistral/mistral-5-nano", [0.105, 0.3, 0.0125, 0.105]),
    ("amazon/ergo-1.0", [1.0, 3.0, 0.03, 1.25]),
    ("subquadratic/subq-savant-1.5", [0.1, 0.5, 0.01, 0.1]),
    ("subquadratic/subq-savant-1.4", [0.1, 0.5, 0.01, 0.1]),
    ("typesafe/jev", [0.042, 0.0, 0.0, 0.042]),
    ("stealth/glyph-cluster:free", FREE),
    ("stealth/crux-alpha:free", FREE),
    ("recursive/flint-v1.1:free", FREE),
    ("reflection/beam-contributor:free", FREE),
];

const LONG: &[(&str, u64, Rates)] = &[
    ("qwen/qwen3.6-plus", 256_000, [2.0, 6.0, 0.2, 2.0]),
    ("qwen/qwen3.7-plus", 256_000, [1.2, 4.8, 0.24, 1.5]),
    ("qwen/qwen3.7-flash", 32_000, [0.1, 0.4, 0.02, 0.125]),
    ("qwen/qwen3.7-flash", 256_000, [0.2, 0.8, 0.04, 0.25]),
    ("claude-haiku-5-5", 100_000, [0.5, 2.5, 0.05, 0.625]),
    ("gpt-5.6-sol", 272_000, [10.0, 45.0, 1.0, 12.5]),
    ("gpt-5.6-terra", 272_000, [4.0, 18.0, 0.4, 5.0]),
    ("gpt-5.6-luna", 272_000, [0.4, 1.8, 0.04, 0.5]),
    ("gpt-6.3-astra", 272_000, [16.0, 60.0, 0.8, 20.0]),
    ("gpt-6.2-astra", 272_000, [16.0, 60.0, 0.8, 20.0]),
    ("gpt-6.2-sol", 272_000, [4.0, 15.0, 0.2, 5.0]),
    ("gpt-6-astra", 272_000, [20.0, 75.0, 2.0, 25.0]),
    ("gpt-6.1-sol", 272_000, [4.0, 15.0, 0.2, 5.0]),
    ("gpt-6.1-terra", 272_000, [2.0, 7.5, 0.1, 2.5]),
    ("gpt-6-sol", 272_000, [4.0, 15.0, 0.4, 5.0]),
    ("gpt-6-luna", 272_000, [0.2, 0.75, 0.02, 0.25]),
    ("xai/grok-4.6", 200_000, [4.0, 12.0, 1.0, 4.0]),
    ("xai/grok-4.7", 200_000, [4.0, 12.0, 1.0, 4.0]),
];

const PEAK: &[(&str, Rates)] = &[
    ("deepseek/deepseek-v4-pro", [1.32, 3.96, 0.044, 1.32]),
    ("deepseek/deepseek-v4-flash", [0.3, 1.2, 0.006, 0.3]),
    (
        "deepseek/deepseek-v4-flash-vision-exp",
        [0.3, 1.2, 0.006, 0.3],
    ),
    ("deepseek/deepseek-v4.1-flash", [0.3, 1.2, 0.006, 0.3]),
    (
        "deepseek/deepseek-v4.1-flash-fast",
        [0.32, 1.16, 0.032, 0.32],
    ),
];

/// The model without the date or the `[..]` it may be named with.
fn family(model: &str) -> &str {
    let model = model.split('[').next().unwrap_or(model);
    match model.rsplit_once('-') {
        Some((name, date)) if date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => model,
    }
}

/// The model's name in the table, also when named without what comes before the `/`.
fn listed(model: &str) -> Option<(&'static str, Rates)> {
    let model = family(model);
    let is = |id: &str| id == model || id.rsplit_once('/').is_some_and(|(_, end)| end == model);
    MODELS.iter().copied().find(|(id, _)| is(id))
}

/// Whether a run that began at `at` pays the peak price: 01:00 to 04:00 and 06:00 to 10:00 UTC,
/// Monday to Friday.
fn peak(at: SystemTime) -> bool {
    let seconds = at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // 1970 began on a Thursday; Monday is 0.
    let weekday = (seconds / 86_400 + 3) % 7;
    let hour = seconds % 86_400 / 3_600;
    weekday < 5 && ((1..4).contains(&hour) || (6..10).contains(&hour))
}

fn cost(id: &str, rates: Rates, counts: Counts) -> f64 {
    let [input, output, cache_read, write] = rates;
    // Anthropic charges twice the input price to write its cache for an hour.
    let write_long = if id.starts_with("claude-") {
        2.0 * input
    } else {
        write
    };
    // No count of tokens comes near what a float cannot hold exactly.
    #[allow(clippy::cast_precision_loss)]
    let part = |tokens: u64, per_million: f64| tokens as f64 * per_million / 1_000_000.0;
    part(counts.input, input)
        + part(counts.cache_read, cache_read)
        + part(counts.write_short, write)
        + part(counts.write_long, write_long)
        + part(counts.output, output)
}

/// What a whole run cost, if the model's price is known. A run is several messages, and their
/// total cannot say how long any one was, so this is the price of short ones.
pub(crate) fn run_usd(model: &str, counts: Counts, at: SystemTime) -> Option<f64> {
    let (id, base) = listed(model)?;
    let high = PEAK.iter().find(|(m, _)| *m == id).filter(|_| peak(at));
    Some(cost(id, high.map_or(base, |(_, rates)| *rates), counts))
}

/// What one message cost, which may be a long one.
pub(crate) fn usd(model: &str, counts: Counts, at: SystemTime) -> Option<f64> {
    let (id, _) = listed(model)?;
    let read = counts.input + counts.cache_read + counts.write_short + counts.write_long;
    let long = LONG.iter().rfind(|(m, over, _)| *m == id && read > *over);
    match long {
        Some((_, _, rates)) => Some(cost(id, *rates, counts)),
        None => run_usd(model, counts, at),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// Monday 2026-12-28 at this hour, UTC, and so many days later.
    fn at(days: u64, hour: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_798_416_000 + days * 86_400 + hour * 3_600)
    }

    fn counts(input: u64, cache_read: u64, output: u64) -> Counts {
        Counts {
            input,
            cache_read,
            output,
            ..Counts::default()
        }
    }

    fn near(found: Option<f64>, expected: f64) {
        let found = found.expect("a price");
        assert!((found - expected).abs() < 1e-9, "{found} not {expected}");
    }

    const MILLION: u64 = 1_000_000;

    #[test]
    fn a_model_is_known_by_its_id_or_the_part_after_the_slash() {
        let some = counts(MILLION, MILLION, MILLION);
        for name in ["zai-org/glm-5.3", "glm-5.3"] {
            near(usd(name, some, at(0, 12)), 1.4 + 0.26 + 4.4);
        }
        near(
            usd("nvidia/nemotron-3-ultra-550b-a55b", some, at(0, 12)),
            3.12,
        );
        near(
            usd("gpt-5.6-terra", counts(10, 100, 3), at(0, 12)),
            0.000_076,
        );
        near(usd("stealth/glyph-cluster:free", some, at(0, 12)), 0.0);
    }

    #[test]
    fn a_model_that_is_not_listed_has_no_price() {
        for name in ["invented-model", "glm", "other/glm-5.3", "llama:free", ""] {
            assert_eq!(usd(name, counts(10, 0, 10), at(0, 12)), None, "{name}");
            assert_eq!(run_usd(name, counts(10, 0, 10), at(0, 12)), None, "{name}");
        }
    }

    #[test]
    fn writing_a_cache_costs_the_input_price_where_none_is_named() {
        let written = Counts {
            write_short: MILLION,
            ..Counts::default()
        };
        near(usd("zai-org/glm-5.3", written, at(0, 12)), 1.4);
        near(usd("qwen/qwen3.8-max", written, at(0, 12)), 2.5);
    }

    #[test]
    fn claude_keeps_its_prices_whatever_its_name_carries() {
        let all = Counts {
            input: 10_000,
            cache_read: 10_000,
            write_short: 10_000,
            write_long: 10_000,
            output: 10_000,
        };
        for (model, expected) in [
            ("claude-sonnet-5-6", 0.02 + 0.001 + 0.025 + 0.04 + 0.1),
            ("claude-opus-5-6[1m]", 0.04 + 0.002 + 0.05 + 0.08 + 0.2),
            ("claude-fable-5-2", 0.08 + 0.002 + 0.1 + 0.16 + 0.4),
            (
                "claude-haiku-5-5-20261001",
                0.001 + 0.000_1 + 0.001_25 + 0.002 + 0.005,
            ),
        ] {
            near(usd(model, all, at(0, 2)), expected);
        }
    }

    #[test]
    fn a_long_message_costs_what_its_tier_says() {
        let at = at(0, 12);
        near(usd("claude-haiku-5-5", counts(100_000, 0, 0), at), 0.01);
        near(
            usd("claude-haiku-5-5", counts(100_001, 0, 0), at),
            0.050_000_5,
        );
        let written = Counts {
            write_long: 200_000,
            ..Counts::default()
        };
        near(usd("claude-haiku-5-5", written, at), 0.2);
        // Three bands: up to 32K, up to 256K and beyond.
        let qwen = |input| usd("qwen/qwen3.7-flash", counts(input, 0, 0), at);
        near(qwen(10_000), 0.000_3);
        near(qwen(100_000), 0.01);
        near(qwen(300_000), 0.06);
        // A run's total says nothing of any one message.
        near(
            run_usd("qwen/qwen3.7-flash", counts(300_000, 0, 0), at),
            0.009,
        );
    }

    #[test]
    fn deepseek_costs_double_at_peak_hours_on_weekdays() {
        let some = counts(MILLION, MILLION, MILLION);
        let cost = |days, hour| run_usd("deepseek/deepseek-v4.1-flash", some, at(days, hour));
        for hour in [1, 3, 6, 9] {
            near(cost(0, hour), 1.506);
        }
        for hour in [0, 4, 5, 10, 23] {
            near(cost(0, hour), 0.753);
        }
        // Friday, then Saturday and Sunday.
        near(cost(4, 2), 1.506);
        near(cost(5, 2), 0.753);
        near(cost(6, 7), 0.753);
    }
}
