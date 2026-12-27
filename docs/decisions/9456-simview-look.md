## #9456 - simview window: the look and the layout of CamCraft

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below. The issue has the
slices; each slice adds its choices here.

## Slice 1: the look

- **The palettes and the fonts come from SolidCraft**: `solidcraft-theme`
  (the dark and the light tokens) and `solidcraft-look` (IBM Plex Sans and
  Mono). They are the look of CamCraft (`docs/decisions/853-part2-kit-fonts.md`).
  Both are at the revision of `crates/ui`, and were in the lock file. The
  licence record is `RECOMMENDED.md`, #655.
- **No edge between our crates.** `docs/decisions/2587-simview-window.md`
  dropped `camcraft-ui-kit`, since the edge changes the crate reach that
  `xtask/` pins. The two SolidCraft crates need no such change. The window
  uses no colour of `camcraft-ui-kit`, so a CamCraft theme file does not
  change it.
- **Only with the feature `window`.** `camcraft-sim`, its default build and
  the release packages do not change.
- **No SolidCraft icon.** `solidcraft-look` has the interface icons as data.
  The window installs the fonts only, and no icon table.
- **The theme of the system**, also when it changes while the window is
  open; dark when the system names none. There is no setting for it yet.
- **Colours of a finding.** FAIL is the palette's `form_error`, NOT JUDGED
  its `surface_ink`, and weak text its `text_dim`. The palette's `warning` is
  2.4:1 on the light panel, so it is not used. A test measures each text at
  4.5:1 or more in the two themes. On a selected row all text has the ink of
  a selection. A contrast does not say which colour it is, so a second test
  holds each of these colours in the two themes.
- **Font sizes.** Each theme takes the sizes of its own palette. The two
  palettes have the same sizes at this revision.
- **The ground of the 3D view** is the viewport colour of the palette, not
  the colour of a field.

## Slice 2: the layout

- **The 3D view is the middle of the window**, and it is large. The NC
  listing is a column at its right, with the line of the playhead and the
  file name in its head. A status bar is below the two. The top panel with
  the result and the side panel with the findings are gone.
- **Cards over the view.** The place of the tool (upper left), the eye
  (upper right) and the playhead (the middle of the lower edge) are cards on
  the picture. A card has the fill of a panel, so each ink of the look reads
  on it at 4.5:1. No text is on the picture itself: what the view says of
  its picture ("Still cutting", a machine that does not pose) is in a card
  below the card of the tool.
- **The cards are in the layer of the view**, not in areas of their own. An
  egui area does a hidden first pass and can ask for the frame again; the
  playhead and a click would then run two times in one frame. Each card
  takes the pointer: a drag or a scroll on a card does not turn the eye.
- **The result is a button** at the lower left: the check's own result line
  without its words in brackets, and the counts of FAIL and NOT JUDGED. It
  opens and closes the card of the findings, which has the full result
  line. The card is open at the start only for a failed check, at its first
  failure. For each other result the view stays free. The button shows the
  result in its colour and in words, so a NOT JUDGED does not look like a
  pass (`docs/decisions/2587-simview-window.md`).
- **A program with no 3D playback** has the refusal and the findings, in
  full, in the place of the view.
- **The card of the tool** shows the tip in the work offset of the move, as
  the program states it, in mm, with the tool and the feed of the move. The
  feed is the word of the program, not a time. The spindle speed is not
  shown: the model of the program does not have it yet.
- **The words of #2587 stay.** "not machine time" is in the card of the
  playhead. "Material only, not a check", the size of a cell and the
  machine sentence are in the status bar, with each warning before them.
- **The status bar names** the unit (mm), the work offset at the playhead,
  the control (the `--dialect`, else the post file) and the machine file. It
  shows only what the caller stated, and no result.
- **The view comes before the listing in the order of the Tab key**, so that
  the keys reach its controls before the many lines of the program. The
  view takes the place that the listing left at the last frame.
- **Each control has a role and a name for a screen reader.** The result
  button has the full result line, the two counts and what a click does.
  The slider, each speed, each row of the card of the tool and each name of
  the status bar say what they are. A card is not a group of its own.
- **Text buttons stay** in this slice. The top bar, the ribbon and the icons
  are slice 3; the tool list is slice 4.
- **The least size** of the window is 760 by 480 points. A view with less
  room than 200 by 160 points inside its edge has the picture alone, with
  no card: a card that does not fit would hide the picture.
- **A name in the status bar is at most 180 points wide.** A longer name
  ends in an ellipsis, and the pointer shows it in full, so that a long
  file name leaves room for the sentences.
