# WinCorrect 0.6.4 for Windows 11

WinCorrect corrects English and Romanized Hindi using local dictionaries, keyboard distances and up to five preceding words. The Rust app needs no Python, internet connection, GPU, installer or administrator access. Keep the executable and data folder together in a writable directory.

## First run

1. Open **WinCorrect.exe**. The input hooks are off until you press **Start typing**.
2. Choose **Try it out**. Type `please snd me `, `kal meetng hai ` or `happy ` with a trailing space. Click a suggestion to accept it. Choose **Show bar** to try the floating version without starting global typing.
3. If the original Python app is running, use its **quit.bat**. Don't run two autocorrect engines at once.
4. Choose **Start typing**. Try `teh speling wrld ` in a normal Notepad window using an English keyboard layout. Expect `the spelling world `. You can now use the floating bar in supported apps. Press Backspace immediately after a correction to undo it. Undo does not apply after Enter or Tab.
5. Use **Hide to tray** to keep WinCorrect running. Click its tray icon or open WinCorrect again to restore the window. If the system tray is unavailable, WinCorrect minimizes to the taskbar.

## Settings

Open **Settings** and select a page by name. Its checkbox pins the page to the sidebar. The header checkbox selects or clears all pins. Choose **Pinned** to filter the list, or **All settings** to see every page. Pins stay in the local file `data/sidebar.ini`.

Use the chevrons to go back and forward. The panel button above the sidebar switches to icons. Click **+** beside a page title to try a phrase, edit app rules or manage pins. **Start typing**, **Pause typing** and **Resume** are available in the sidebar and the WinCorrect menu.

Choose **Settings → Appearance → Window controls** for the native Windows title bar or Mac-style buttons. Mac is the default. The red, yellow and green window buttons close, minimize and maximize or restore the window. Drag the empty area along the top to move it. Double-click there to maximize or restore.

Both switches under **Startup and closing** are off by default and save immediately.

- **Run on Windows startup** starts typing assistance in the tray when you sign in to this Windows account. Windows can also disable startup apps. If WinCorrect does not start, check Windows Settings → Apps → Startup. Turn the switch off before moving or deleting WinCorrect, then enable it again in the new location if needed.
- **Minimize on close** sends WinCorrect to the tray when you click the red close button or press Alt+F4. Your current typing state stays the same. With this switch off, closing exits WinCorrect. **Quit WinCorrect** always exits, as does the quit shortcut while typing assistance is running.

![Settings](Settings.png)

## Floating suggestions

Type in an English-layout text field with WinCorrect active. Choose one of up to three options by clicking it. Completions append the remaining letters, next words add a word, and emoji keep what you typed. All three add a trailing space. Press **Esc** to dismiss the bar. The bar closes on a focus change or after 5.2 seconds. The app requests predictions after a brief pause in typing. It centers four logical pixels above the insertion point, flipping below near the top of the screen and staying within the monitor work area. WinCorrect tries the native caret, then Windows UI Automation caret and selection coordinates. In an approved text field with no usable caret, it uses a recent anchor or pointer inside the field, falling back to the field itself. This placement is approximate. The popup stays hidden if the field cannot be safely identified.

**Settings → Typing** includes separate switches for the bar, emoji and accepting the first result with Tab. Tab acceptance is off by default. Switches apply and save immediately. Turning off suggestions also hides the popup, clears pending updates and disables suggestions on the Try it out page. With Tab acceptance on, a visible suggestion takes priority over moving to the next field. Use Escape first to dismiss. Your earlier four typing preferences, application rules and shortcuts are retained.

- Try `good mor` to complete “morning”, `kya kar ` for next words, and `happy ` or `shukriya ` for emoji.
- The bar only appears for accessible text controls or windows exposing a native caret. Focus is checked again before insertion. Some browsers, games, apps with custom controls or elevated windows may not expose a usable target.
- Use the current-app toggle to exclude a program. Quitting WinCorrect stops the hooks. It runs for your signed-in user only.
- Edit `data/continuations.txt` after quitting WinCorrect to prioritize next words for a context of one to five words. For example, `see you=soon tomorrow` gives those words priority. Do not put confidential text in this file.

## Personalization

Choose **Start typing** to begin using WinCorrect in supported apps. **Settings → Personalization → Learn from my typing** is on by default in this build. Turn it off to stop gathering and applying preferences. Your profile remains available if you turn learning back on. **Clear learning** deletes it after confirmation. **Try it out** uses the profile for suggestions without changing it.

WinCorrect counts repeated words and adjacent word pairs from its 3,072-entry vocabulary. Selecting a word in the bar has the weight of three occurrences. Undoing a correction reduces the preference for its proposed word. Automatic changes do not count as user choices. Use the custom dictionary for names or words outside the vocabulary.

The model uses up to five preceding words. The personal profile adds a preference based on the last word and current prefix. It keeps at most 1,024 pairs, reduces older weights every 512 observations and omits single positive observations when saving. Repeating a word just once per session may never promote it. Personal preferences help choose between close spellings. Manual fixes and protected-word checks still take priority.

WinCorrect saves changes about every 45 seconds and on normal exit. Windows DPAPI protects **%LOCALAPPDATA%\Swar\preferences.bin** for the current Windows user. The profile stores numeric vocabulary IDs and scores without a chronological log. It can reveal word preferences to software running under your account. Pause WinCorrect in sensitive apps. Copies on the same account share the same profile. Clearing learning leaves the separate exceptions file and dictionaries alone.

![Personalization](Personalization.png)

### What the tests show

In a replay of 12 deliberately repeated test pairs, the target ranked first in 2 cases before personalization and 12 after three repetitions of each pair. For “we lve”, the engine initially abstained and corrected it to “we love” after six repetitions of “we love”. These checks replay the exact preferences being taught. They demonstrate adaptation. General accuracy on your writing remains unmeasured. The encrypted test profile with one repeated pair was 3,302 bytes.

## Five-word context

WinCorrect remembers up to five finished words in memory while you type in one field. It includes accepted suggestions and corrected spellings. The most specific matching phrase takes priority. The neural model also uses earlier words to rank completions and to help break ties between close spelling candidates. The nearest two words guide language switching. Manual fixes and protected words keep priority. Sentence endings, switching fields, pausing and many editing actions clear the context. WinCorrect cannot see words you typed before activating it.

In **Try it out**, compare "everyone i would like to th" with "sometimes i would like to th". The first choice changes from "thank" to "think". Type "thnk " instead of "th" to test the corresponding correction. These two examples have explicit entries in the local continuations file.

See [the five-word comparison](CONTEXT.md) for measured changes.

## Appearance

New installations start in Solid dark mode. Existing settings are retained. Choose Windows, light or dark mode. Pick Windows for the accent to follow your system color, or choose one of four swatches. Windows colors are adjusted for contrast. Mica uses the system main-window material. Acrylic uses the Windows blur material with soft accent reflections. WinCorrect never captures the desktop to render this effect. The borderless controls and suggestion bar render at the monitor’s DPI. Solid disables the translucent backdrop. Effects depend on the Windows version, compositor and transparency settings.

Choose Tiny (26 logical pixels), Small (30) or Regular (36) and one to three choices. The sample in Appearance illustrates the size even when suggestions are disabled. Appearance changes save immediately.

![WinCorrect Appearance](Appearance.png)

## Controls

| Default | Action |
| --- | --- |
| Ctrl + Alt + H | Pause or resume |
| Ctrl + Alt + S | Show settings |
| Ctrl + Alt + F8 | Toggle the foreground application |
| Ctrl + Alt + F7 | Switch between standard and Unicode input for the foreground app |
| Ctrl + Alt + F9 | Show the foreground app rule |
| Ctrl + Alt + Q | Quit |

Shortcuts work after starting, including while paused. Choose unique combinations on the Shortcuts page and click **Save changes**. Avoid combinations other apps use. Start typing also saves pending settings. Restore defaults changes the form until you save. App rules use executable names such as `code.exe`, separated by commas. Changes made by app shortcuts are saved immediately.

## Privacy and limitations

While active, the app uses a low-level Windows keyboard hook, mouse clicks and focus changes to track the current word. It keeps a short context and a one-step undo in memory. It never requests the focused field's text or uses the clipboard. The personal profile uses aggregate vocabulary counts. WinCorrect does not retain full sentences or upload typing data. Rejected words are remembered for this session. If you also enable **Remember undone corrections**, the original words you explicitly undo are appended to `data/ignored.txt` in plain text. Remove them after quitting WinCorrect. App rules and shortcuts are kept in `data/settings.ini`.

WinCorrect skips known password managers, native password controls and fields without a positive non-password response from Windows UI Automation. Apps can expose inaccurate or outdated field information. Pause before sensitive typing and exclude apps where corrections are inappropriate. A field check may delay or skip the first word. Some web apps, custom editors, elevated windows and non-English keyboard layouts may not work. Punctuation assumes a US-style layout. Start with normal user privileges.

## Local language data

The original project's dictionary and spelling databases are copied into this folder with their license files. The original installation is unchanged. Edit the local copies of `my_words.txt`, `fixes.txt`, `phrases.txt` and `hinglish.txt` after quitting WinCorrect. Personal dictionary changes in the two projects do not sync. The model includes corpus-derived suggestions which can be informal or inappropriate. Review data licenses before redistribution.

The app combines a 176,672-parameter next-word network with a 2,304-weight context layer, local word-pair and three-word tables, a short editable chat phrase list, and keyword emoji. The runtime uses 8-bit matrix weights, a 3,072-entry vocabulary, and CPU inference in Rust. It needs no model server. Predictions use up to five preceding words and the current prefix. If the optional context weights are missing or belong to a different base model, the neural part falls back to the two-word network. It can miss context, spelling variants or slang. Suggestions are optional and always need explicit acceptance.

Training used the original English word-pair counts and the training split of the PHINC corpus. Every tenth PHINC row is held out. Local training used Python, CPU PyTorch and NumPy. `neural.py` writes the model weights and `train.py` rebuilds the statistical table. The 3,076-byte prefix.bin adds frequency weights for partial words. Running prefix.py after neural.py rebuilds those weights for the new vocabulary. The optional context.py script trains the additional layer from PHINC sentences and English translations and builds common_context.txt. It uses the same training split. See [the earlier benchmark](BENCHMARK.md) for the original model and [the latest results](CONTEXT.md) for this release.

## Developer commands

Use a Windows x64 Rust MSVC toolchain with Visual Studio C++ build tools. Python is only needed for the optional evaluation and model builder. Run from this directory.

```powershell
cargo test --locked --release
cargo build --locked --release
Copy-Item target\release\wincorrect.exe .\WinCorrect.exe -Force
python compare.py "$HOME\Downloads\hinglish-autocorrect"
# Optional extra tests with eval.txt and phinc.csv
python compare.py "$HOME\Downloads\hinglish-autocorrect" "path\to\research-folder"
# Optional offline rebuild of suggest.db after quitting WinCorrect
python train.py "path\to\english_pairs.txt" "path\to\phinc.csv"
# Optional neural rebuild and evaluation after quitting WinCorrect
python neural.py "path/to/english_pairs.txt" "path/to/phinc.csv"
python prefix.py "path/to/english_pairs.txt" "path/to/phinc.csv"
python context.py "path/to/phinc.csv"
python evaluate.py "path/to/phinc.csv"
python compare_context.py "path/to/phinc.csv" "path/to/previous-WinCorrect-folder"
```

Benchmark mode runs the correction engine without installing keyboard hooks. The normal GUI uses the data folder next to the executable. The Rust source, locked dependencies and comparison scripts are included. The original SVG assets live in icons. Run **python icons/build.py** with Pillow after editing the artwork to regenerate the compact masks and multi-size Windows icon. The executable needs no Python or SVG renderer.

Settings and sidebar icons come from [Lucide](https://lucide.dev/) 1.97.0. The SVGs, 72 px alpha masks and [license](icons/lucide/LICENSE) ship together. The app loads the masks from the executable. The learning profile keeps its original Swar folder for compatibility.
