---
name: Swar
description: Native Windows typing preferences and caret suggestions
colors:
  primary: "#0079D6"
  iris: "#7568E4"
  jade: "#209382"
  amber: "#D78A49"
  rose: "#CE6492"
  dark-rail: "#131517"
  dark-base: "#1D1E20"
  dark-group: "#292C30"
  dark-ink: "#F8F9FB"
  dark-hint: "#B7BCC3"
  light-rail: "#E9EEF4"
  light-base: "#F6F7F9"
  light-group: "#FFFFFF"
  light-ink: "#191D21"
  light-hint: "#505863"
typography:
  headline:
    fontFamily: "Segoe UI Variable Display"
    fontSize: "32px"
    fontWeight: 600
  title:
    fontFamily: "Segoe UI Variable Text"
    fontSize: "18px"
    fontWeight: 600
  preference:
    fontFamily: "Segoe UI Variable Text"
    fontSize: "16px"
    fontWeight: 400
  body:
    fontFamily: "Segoe UI Variable Text"
    fontSize: "15px"
    fontWeight: 400
  label:
    fontFamily: "Segoe UI Variable Text"
    fontSize: "15px"
    fontWeight: 600
  hint:
    fontFamily: "Segoe UI Variable Text"
    fontSize: "14px"
    fontWeight: 400
  sample:
    fontFamily: "Segoe UI Variable Text"
    fontSize: "18px"
    fontWeight: 400
rounded:
  navigation: "8px"
  button: "9px"
  group: "11px"
spacing:
  rail-inset: "12px"
  row-inset: "20px"
  workspace-inset: "34px"
components:
  button-primary:
    rounded: "{rounded.button}"
    typography: "{typography.label}"
    height: "39px"
  button-secondary:
    rounded: "{rounded.button}"
    typography: "{typography.label}"
    height: "40px"
  input:
    rounded: "{rounded.group}"
    typography: "{typography.sample}"
    height: "57px"
  navigation:
    rounded: "{rounded.navigation}"
    height: "42px"
  preference:
    typography: "{typography.preference}"
    height: "58px"
  suggestions:
    height: "26px"
---
# Design System: Swar

## Overview

**Creative North Star: "The Windows typing panel"**

Swar keeps writing controls close to the text they affect. The persistent navigation pane carries the app identity. The adjoining workspace uses quiet groups and a prominent typing action.

The user can read a setting, see its effect in a short example and flip its switch on the same row. Material and accent choices carry through to the compact suggestions at the caret.

**Key Characteristics**

- Borderless groups with aligned switches
- Sentence case labels and short hints
- A live preview at the selected size

## Colors

### Primary

Use the Windows accent for primary actions and enabled switches. The primary token is the fallback. Iris, Jade, Amber and Rose offer explicit alternatives. Adjust luminance for the current mode before deriving control colors.

### Neutral

The charcoal and pearl tokens describe base paints before tint and composition. Each mode has separate colors for the navigation pane, workspace, preference groups, text and hints. Source colors in `src/skin.rs` use Windows COLORREF byte order.

## Typography

The page heading uses the largest semibold role, followed by smaller section titles. Regular preference names sit above muted hints. Reserve semibold labels for actions and selected navigation. Use the sample role for editable and corrected phrases.

## Layout

The client area measures 908 × 610 logical pixels. Navigation occupies 220 px. The 620 px workspace column begins at x = 254. Keep the title on the same row as status and the primary action. Recalculate fonts and control bounds at the monitor DPI.

## Elevation & Depth

Mica uses the main window backdrop. Acrylic adds accent reflections over native blur. Solid uses opaque fills. Tone changes separate surfaces without custom shadows.

## Shapes

Round only the outer ends of a preference group. Use a capsule for the 42 × 22 px switch. The original SVG icons use rounded strokes and monochrome masks that follow the control color.

## Components

- **Buttons** pair a compact icon with an action. Hover and keyboard focus change the fill. Disabled actions lose emphasis.
- **Fields** use a single continuous fill through the editable area. Focus mixes 12% accent into the group color.
- **Navigation** uses a tinted selection with a matching icon. Keep Try it out and Settings in the sidebar, with utility actions at the bottom. Settings opens the startup and closing switches above five preference categories. Each category has a back arrow.
- **Switches** move the thumb with a 155 ms cubic ease-out when Windows allows animation.
- **Suggestions** show one to three choices. Tiny, Small and Regular use 26, 30 and 36 px heights respectively. Center the bar 4 logical pixels above the caret and flip below when needed.

## Do's and Don'ts

- Do pair the status dot with a readable state label.
- Do use the same density settings in the preview and floating bar.
- Don’t draw outlines or separators around settings.
- Don’t let the suggestion window take focus from the active editor.
