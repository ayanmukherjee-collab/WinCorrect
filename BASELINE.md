# Swar benchmark on the development PC

The final x64 release and the installed Python 3.12.10 project processed identical inputs with the same starting language databases and personal words. The default suite generates middle-letter deletions and swaps from 50 sentences. It passes the preceding correct words, so errors do not cascade. The suite was also used while tuning. Treat it as a regression check, not a forecast of real typing accuracy.

## Engine results

Median of five fresh processes per implementation, Python first. Each process evaluates all 905 tokens in the same order. Timing covers the correction call, excluding Windows key delivery. Load includes Python engine imports or Rust engine initialization, excluding process startup and input parsing. Memory is the process working set at the end of the suite, including shared pages and harness overhead. Both use cached OS data after the first pass. Results can change with system load.

| Measure | Python | Rust |
| --- | ---: | ---: |
| Working set | 33.50 MiB | 16.36 MiB |
| Engine load | 119.73 ms | 20.26 ms |
| English mean | 0.510 ms | 0.166 ms |
| English median | 0.087 ms | 0.042 ms |
| English 95th percentile | 2.184 ms | 0.612 ms |
| Mixed mean | 0.383 ms | 0.082 ms |
| Mixed median | 0.153 ms | 0.079 ms |
| Mixed 95th percentile | 1.502 ms | 0.270 ms |
| English restored | 229/267 (85.8%) | 234/267 (87.6%) |
| Mixed restored | 98/240 (40.8%) | 100/240 (41.7%) |
| Wrong replacements on typos | 4 | 4 |
| Clean words preserved | 398/398 | 398/398 |

The Rust engine recovered seven extra typos and skipped 169. Some simulated deletions produce valid chat spellings such as `nhi`. Leaving these alone counts as a miss. The extra spelling evaluation had 271 vs 272 exact matches on 400 cases and 17 vs 18 wrong replacements. Rust was slower on that particular secondary run (0.917 vs 0.660 ms mean). On 15,305 unmodified PHINC tokens both changed 143. This is a change count, not a human judgment of incorrect corrections.

## Full application

On a separate Windows test desktop, the active Rust app settled at about 43.3 MiB working set and 14.8 MiB private committed memory. One sample during activation was 51.7 MiB. The test desktop had no Explorer notification area, so Hide to tray fell back to minimizing. This was an idle measurement with hooks installed, without physical typing or a normal browser session. Memory may increase as Windows accessibility providers and database caches load. There is no hard 50 MiB limit. The Python comparisons above cover the engine only.

Five Rust tests passed, including regression examples, settings, undo, replacement events and hidden native edits. The edit test replayed generated characters into single-line, multiline and password controls. Separate GUI checks covered all four pages, saving and restoring settings, corrected preview text and accepting an emoji. End-to-end physical input, elevated apps and browser fields remain unverified in Rust.

## Prediction baseline

The 604 KiB suggestions database contains 18,396 contexts learned from English word-pair counts and the training split of PHINC. On every tenth PHINC row, given the previous one or two actual words, it offered a word list in 10,205 of 13,105 positions. The first word matched 1,153 times (8.8%). The top three matched 1,798 times (13.7% across all positions). This measures word prediction before typing any prefix. It excludes emoji shortcuts and spelling correction. The preview can also complete partially typed words.

See README.md for reproduction commands. The optional extra tests expect the original research files. No raw private typing is needed.
