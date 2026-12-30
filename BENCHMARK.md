# Swar 0.3 update

The comparison uses the same 0.2 and 0.3 Rust evaluators in mode 3, with matching emoji enabled. Both see the original PHINC holdout and the previous one or two true words. Shorter words are excluded when the prefix would reveal the entire word. These are development benchmarks, not blind estimates of everyday accuracy.

| Letters entered | Eligible words | Previous top three | New top three | Additional hits |
| --- | ---: | ---: | ---: | ---: |
| 1 | 12,796 | 5,066 (39.59%) | 5,140 (40.17%) | 74 |
| 2 | 10,347 | 5,078 (49.08%) | 5,130 (49.58%) | 52 |
| 3 | 7,645 | 4,736 (61.95%) | 4,759 (62.25%) | 23 |

The new predictor adds a small prior for frequent words when completing a partial prefix. The model and autocorrection decisions are unchanged. In a representative run, the two-letter completion call averaged 41 µs, excluding typing delay and rendering. The bar is now 26 logical pixels tall by default, previously 46. Native control tests, previews and toggling do not guarantee support in every third-party app.

The measurements below are the historical baseline for 0.2. See README.md for the current settings.

# Swar 0.2 for Windows 11

## What changed

The offline predictor combines a small neural network, a cached context table and short editable chat continuations. It supplies completions, next words and keyword emoji to a floating Windows bar. The autocorrection algorithm is unchanged. The **Try it out** page can display the bar before you turn on global typing.

![Actual suggestion bar after typing happy](suggestions.png)

## Prediction quality and cost

The original predictor is replayed by the new evaluator using the same suggestion database, opening the table for each call as in 0.1. Its next-word results exactly match the original 0.1 measurements. Each metric is the median of three runs with varied ordering. Timings are per call, excluding UI work, model loading, and the approximately 24 ms typing delay used to avoid unnecessary updates. Other work on this PC can affect timing.

| Predictor | Next word in top 3 | After two letters in top 3 | Mean next-word time | Mean completion time |
| --- | ---: | ---: | ---: | ---: |
| Original table | 13.72% | 30.95% | 843 µs | 1,119 µs |
| Cached table only | 13.72% | 30.95% | 9 µs | 183 µs |
| Neural model with dictionary fallback | 16.18% | 49.02% | 66 µs | 39 µs |
| Combined, emoji off | 17.01% | 49.14% | 84 µs | 50 µs |
| **Combined, emoji on (default)** | **16.96%** | **49.08%** | **79 µs** | **46 µs** |

Across 13,105 held-out next-word positions the default found 2,222 actual words versus 1,798 originally. Top-one accuracy went from 8.80% to 9.54%. After two letters, on 10,347 words longer than two letters, the default found 5,078 actual words versus 3,202. Top-one accuracy went from 21.48% to 35.00%. Matches require the exact word. Emoji take one of the three slots when triggered and are never counted as correct words. This benchmark does not measure whether users like the suggested emoji.

Every tenth PHINC row was excluded from training. The evaluation provides the previous one or two true words. It does not simulate incorrect preceding words, field transitions, UI latency, or arbitrary English prose. This is the same split used during development, not a separate blind study. Tests use mixed-language messages and do not establish English-only prediction quality. Many next words remain unpredictable.

**Why the new build is faster.** Database reuse accounts for much of the improvement. For next words the neural ranking costs more than a cached table lookup alone. It provides fuller coverage and better predictions. For prefixes, it can often avoid a more expensive dictionary search. The default 95th percentile is 122 µs for next words and 72 µs for two-letter completions.

## RAM and autocorrection

Five interleaved runs of each actual executable, with the same original 905 test tokens and dictionaries. Times are medians of the five per-run means. Windows working sets include shared memory.

| Metric | Swar 0.1 | Swar 0.2 |
| --- | ---: | ---: |
| Engine working set after correction test | 16.36 MiB | 17.07 MiB |
| Engine initialization | 23.03 ms | 25.21 ms |
| English correction mean | 0.196 ms | 0.185 ms |
| Mixed correction mean | 0.152 ms | 0.170 ms |
| English exact | 234/267 | 234/267 |
| Mixed exact | 100/240 | 100/240 |
| Clean tokens preserved | 398/398 | 398/398 |

The two programs returned the same text for every test token. Small differences in correction timing varied with load. On a separate Windows test desktop the updated app settled near **43.7 MiB** with hooks installed, compared with about **43.3 MiB** in the earlier build's isolated test. Private committed memory was about 14.7 MiB. Startup briefly reached 50.8 MiB in sampled readings. No hard RAM cap applies. The desktop lacked an Explorer tray and minimized the app. This idle test does not include a full browser or prolonged typing session.

## Training and verification

CPU PyTorch 2.9.1 trained 176,672 parameters for seven epochs on 150,290 usable examples. Examples come from the original mixed-language training rows and a reproducible weighted sample of English word pairs. The 3,072-entry vocabulary includes two special symbols. Two 24-dimensional embeddings feed a 32-unit hidden layer. The exported model uses 8-bit matrix weights and occupies 230,070 bytes. The app evaluates the network in Rust without Python, a GPU, or network calls. Emoji are rule-based.

Seven Rust test functions passed. Checks included settings compatibility, native single-line, multiline and password controls, undo, typed prefixes, emoji and stale choices. GUI checks confirmed the popup's no-activation style, emoji insertion from the floating preview and settings restoration after restart. The global hooks started on an isolated desktop. Live physical typing and popup insertion across third-party fields were not verified end to end. Password detection is best effort. Pause for sensitive input.

See [README.md](README.md) for usage and reproduction instructions. In measurements.txt, modes 0–4 are the original table, network with dictionary fallback, combined without emoji, combined with emoji, and cached table. The original Python comparison is preserved in [BASELINE.md](BASELINE.md).
