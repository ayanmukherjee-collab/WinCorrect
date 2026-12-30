# Swar 0.5 compared with the local two-word build

The new version found the target among three suggestions 84 more times in 25,975 next-word tests. Gains were small and varied with language and prefix. The two-letter Hinglish first choice was slightly less accurate. Your two-choice setting shows only the first two results. Top-three numbers describe the engine with all slots available.

| Held-out inputs | First choice before | First choice now | Top three before | Top three now |
|---|---:|---:|---:|---:|
| Hinglish next word, 13,105 | 9.84% | 9.95% | 17.01% | 17.12% |
| English next word, 12,870 | 9.57% | 9.80% | 16.87% | 17.40% |
| Hinglish after two letters, 10,347 | 35.63% | 35.60% | 49.62% | 49.76% |
| English after two letters, 10,081 | 38.30% | 38.85% | 56.04% | 56.67% |

## Corrections

| Measure | Two words | Up to five |
|---|---:|---:|
| Original words recovered out of 29,023 simulated typos | 16,332 | 16,356 |
| Wrong replacements of simulated typos | 815 | 818 |
| Changes to 15,076 unmodified corpus words | 206 | 209 |

Unmodified corpus text includes slang and spelling errors. A change to an unmodified word is a caution signal, not necessarily a mistake. The comparison uses single middle-letter deletions and neighboring swaps in words four to fifteen letters long. Each case gets the preceding unmodified words. It does not measure typing sessions or accumulated mistakes.

## Local performance

The new prediction engine used 15.2 to 16.1 MiB of working memory across these tests, compared with 14.5 to 15.5 MiB previously. Median next-word inference was 33 to 38 microseconds and two-letter completion took 18 to 26 microseconds. Correction medians were 32 to 67 microseconds. Timings vary with CPU activity and exclude UI, debounce timers, field checks, and Windows input delivery. The added layer uses 2,440 bytes on disk. Recurrent phrase data adds about 18 KB.

## Method

The local comparison uses every tenth PHINC row in both the original and translated columns, excluded from training. The columns correspond to the same sentences. The old executable reads its original data with up to two earlier words. The new one reads up to five. Predictions exclude emoji. The figures compare complete builds including the expanded phrase list. They do not isolate the neural layer. Prediction results use three passes. Correction results use one. These development checks informed safeguards, so the results are indicative. No personal typing was used. See [the raw output](context-results.txt) and [the comparison script](compare_context.py).
