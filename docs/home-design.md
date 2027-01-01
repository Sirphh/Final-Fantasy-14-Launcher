# Home screen design

Sizes and colors of the Home screen, which are the same in both interfaces. The header is the same on every page. The last two sections cover what the other pages do with the artwork, and the News, Patch Notes and Settings pages.

| | GPUI, in `apps/gpui/src` | Qt, in `apps/qml/ui` |
| --- | --- | --- |
| Header and Home | `ui/header.rs`, `ui/home.rs`, `ui/news.rs`, `ui/launch.rs` | `Header.qml`, `Home.qml`, `HomeTitle.qml`, `NewsPanel.qml`, `EventTile.qml`, `LaunchBlock.qml` |
| Formulas | `ui/home.rs` | `Geometry.qml` |
| Artwork | `artwork.rs` | `Backdrop.qml` |
| Colors | `theme.rs` | `Themes.qml`, `App.qml` |
| Interface size | `zoom.rs` | `Main.qml`, `SizeBar.qml` |

The pictures and their accents are listed once for both, in [`artwork.rs`](../crates/aethergate-core/src/artwork.rs) of the core.

| Full window, 1280 × 800 | Half screen, 960 × 1080 |
| --- | --- |
| ![Home in a full window](home.png) | ![Home in half a screen](home-half.png) |

All numbers are logical pixels at scale 1. Positions start at the window's top left corner, and rectangles read as x, y, width × height. A percentage after a color is its opacity. Colors belong to the Dark theme unless a section says otherwise. *Accent* is the [color that follows the picture](#accent).

## Arrangement and scale

- Use the **wide** arrangement when the window is at least 1000 wide and at least 1.15 times as wide as it is high. Use the **tall** one otherwise.
- Wide scale is `min(width / 1280, height / 800)`. Tall scale is `min(width / 960, height / 1080)`. Keep both between 1 and 1.5.
- Multiply every size by the scale. Lines, borders, slide dots, status text and the sign-in form keep their size.
- The smallest window is 760 × 470.

| Element | Wide, 1280 × 800 | Tall, 960 × 1080 |
| --- | --- | --- |
| Header | 0, 0, 1280 × 144 | 0, 0, 960 × 144 |
| Artwork | 0, 0, 1280 × 720 | 0, 0, 960 × 780 |
| Dawntrail logo image | 18, 194, 380 × 190 | 18, 400, 380 × 190 |
| Subtitle line | 44, 365, height 40 | 44, 572, height 40 |
| Learn More | 44, 415, 130 × 44 | 44, 621, 130 × 44 |
| News | 32, 560, 590 × 208 | 32, 696, 896 × 208 |
| First event tile | 638, 554, 290 × 100 | 32, 920, 442 × 128 |
| Second event tile | 638, 668, 290 × 100 | 486, 920, 442 × 128 |
| Version picker | 948, 598, 300 × 30 | 628, 478, 300 × 44 |
| Play | 948, 636, 300 × 88 | 628, 528, 300 × 88 |
| Links under Play | 948, 724, 300 × 44 | 628, 616, 300 × 46 |

How it stretches:

- Side and bottom margins are 32. The launch block is 300 wide and stays on the right.
- **Wide:** News, tiles and the launch block all end at the bottom margin. The tiles take 32.37% of `width - 384`, but at least 200. They sit 16 to the right of News, which takes the rest, and 20 to the left of the launch block. The title is centered between the header and the panels, then moved up 6.
- **Tall:** News and the tiles span the window. The tiles share the width with 12 between them, 16 below News. The title ends 31 above News and the launch block ends 34 above it. Spare height goes above the title.

### Short windows

The header stays in place. The title shrinks first, then the tiles in the tall arrangement, then headlines drop from four to two. Below that the page scrolls. With `body = height / scale - 176` and `news = 52 + 39 * rows`:

| | Wide | Tall |
| --- | --- | --- |
| Tile height | `(news - 8) / 2` | `body - 458`, from 80 to 128 |
| Headlines | Most rows, 4 to 2, where `body - news >= 161` | Most rows, 4 to 2, where `body - 63 - tile - news >= 187` |
| Title scale | `(body - news - 22) / 231`, from 0.6 to 1 | `(body - 63 - tile - news) / 231`, from 0.8 to 1 |

The title scale applies to the whole title block, on top of the window's scale. Learn More stays at least 32 high with 13 px text and 16 padding.

Below 820 wide, the logos and "Aethergate" shrink to 76% around the point 32, 49, so the account menu fits beside them.

### Interface size

**Settings → Appearance → Interface size** is a sliding bar from 70% to 100% for the whole app, with a **Reset to default** button that goes back to 100%. The shared settings store it as `interface_size`, in whole percent. Apply a new size when the player lets go of the bar, because resizing moves the bar out from under the pointer. With `size` as a fraction, such as 0.8:

- Divide the window by `size` and lay Home out in that room. At 80%, a 1280 × 800 window has room for 1600 × 1000. The room decides the arrangement, and it is the `width` and `height` in every formula here.
- Multiply the scale by `size` before keeping it between 1 and 1.5, so Home grows with the real window and not with the extra room.
- Multiply every finished length by `size`. Lines and borders stay at least 1 px thick.
- Draw status text and the sign-in form at `min(1, size * scale)`. They get smaller only when Home is smaller than its mockup.

## Artwork

The picture fills the window's width and covers its box without distortion. Two layers sit on top, both in the page color `#111113`:

| | Wide | Tall |
| --- | --- | --- |
| Bottom edge of the artwork | 90% of the height | 72.2% of the height |
| Fade into the page, 0% to 100% | from 50% of the height to the bottom edge | from 45% of the height to the bottom edge |
| Darkening behind the tabs | 95% at the top, 78% at 19% of the height | same |
| End of the darkening | 0% at 34% of the height | same |

The 78% stop never sits higher than 4 below the header. The Crystarium's darkening is lighter: 72% at the top, 36% at 19% of the height and 0% at 30%.

The copyright credit "© SQUARE ENIX" is 10 px in `#BCBCC2`, against the right margin and 8 above the bottom of the page.

### Pictures

The slide dots, the rotation and the choices in Settings follow this order. A custom picture is the first slide and pauses the rotation. To add a picture, put the file in `assets/artwork`, add an entry to the list in [`artwork.rs`](../crates/aethergate-core/src/artwork.rs) and a line to [`assets.qrc`](../apps/qml/assets.qrc).

| Picture | Title | Subtitle | Learn More | Focus x, y | Accent | Accent in Light |
| --- | --- | --- | --- | --- | --- | --- |
| `tural.jpg` | The Dawntrail logo | Journey to Tural | `/dawntrail/` | 0.72, 0.22 | `#E0B67B` | `#86570F` |
| `crystarium.jpg` | The Crystarium | Shadowbringers | `/shadowbringers/` | 0.5, 0.4 | `#7BC7E0` | `#14657A` |
| `pictomancer.jpg` | Pictomancer | A new job in Dawntrail | `/jobguide/pictomancer/` | 0.5, 0.4. Tall: 0.28, 0.4 | `#E0B67B` | `#86570F` |
| `coerthas.jpg` | Coerthas | Heavensward | `/heavensward/` | 0.5, 0.3 | `#7AB6E1` | `#2671A7` |
| `sharlayan.jpg` | Old Sharlayan | Endwalker | `/endwalker/` | 0.5, 0.45 | `#E8C573` | `#886616` |
| `mare-lamentorum.jpg` | Mare Lamentorum | Endwalker | `/endwalker/` | 0.6, 0.35 | `#A473E8` | `#8847E1` |
| `kugane.jpg` | Kugane | Stormblood | `/stormblood/` | 0.59, 0.3 | `#F0B46A` | `#9D5E10` |
| Custom | The game logo | Explore Eorzea | Play Guide | 0.5, 0.5. Portrait: 0.5, 0.15 | Computed | Computed |

- **Learn More** opens these pages on `https://na.finalfantasyxiv.com`.
- When a window crops a picture, the focus decides what stays: `x = (box width - picture width) * focus x`, and the same for y.
- A custom portrait takes the right 55% of the window in the wide arrangement. It blends into the page color over the left 45% of its own width.
- Slides cross-fade over 700 ms, and the accent and the darkening behind the tabs change along with them. Rotation is optional and changes the slide every 30 seconds.

## Accent

The accent belongs to the picture on screen and is the same on every page. Surfaces stay neutral.

| Used for | Style |
| --- | --- |
| Play and the other main buttons | Flat accent, label `#141416`. Hover blends 16% white into the fill |
| Underline of the active tab, links, small headings, tooltip titles | Accent |
| Selected choices | Fill of 18% accent over the card color, border in the accent, label in the text color |
| Switches, size bar and progress bars | Accent |
| Keyboard focus | A 1 px border in the accent. A filled button gets a ring around it instead: a 2 px gap in the card color, then 2 px of accent |

Light has its own, darker accents with white labels, and hover blends in 12% black. The artwork is dark in Light too, so the header and the title keep the bright accent there.

The core computes the accent of a custom picture on a worker, once, while it decodes the file:

1. Resize the picture to 120 × 75. Skip pixels with an HSV saturation or value below 0.3.
2. Sort the rest into 36 bins by hue, and weigh each pixel by `saturation * saturation * value`.
3. Score each bin with its own weight plus half of each neighbor's. The best one gives the hue, at its middle, and the saturation, as its weighted average kept between 0.62 and 0.85. The HSL lightness is 0.68.
4. If no pixel qualifies, use `#F4F4F5`.
5. For Light, lower the lightness until the contrast with the page is at least 4.5:1.

## Fonts

Roboto for all interface text and Noto Serif for "Aethergate", the title and the tile titles. Where they aren't installed, use Noto Sans and Liberation Serif on Linux, and Segoe UI and Georgia on Windows. Check for the font first, because the system's own substitute can have different widths.

## Header

| Element | Position and size | Style |
| --- | --- | --- |
| Game logo, `ffxiv-online.png` | 32, 16, 232 × 72.5 | |
| Divider | 286, 28, 1 × 44 | `#FFFFFF` 22% |
| Crystal, `crystal.png` | 311.5, 35.5, 27 × 27 | |
| "Aethergate" | 351, 34, line height 32 | Noto Serif 23, `#F4F4F5` |
| Tabs | From 32, 96, height 48 | Roboto 17 in `#F4F4F5`, 22 padding on each side, no gap. The active one is bold. Hover fill `#FFFFFF` 9% |
| Underline of the active tab | Bottom of the header, 3 high, as wide as the tab | Accent, top corners rounded by 2 |
| Account and window buttons | 16 from the top and right, 44 high | One plate, `#111113` 78%, corners 8 |
| Account label | 16 from the plate's left edge | Roboto 14, `#F4F4F5`, with the small caret |
| Minimize, maximize, close | 44 × 44 each | `#F4F4F5` lines, 1.8 wide, in a 23 box. Hover: `#F4F4F5` 14%, close `#B23643` |

- Tab labels sit 1 below the middle of the tab.
- The regular label sets a tab's width. The bold one is centered in the same space, so the tabs never move.
- The caret is a filled triangle about 4 wide and 3 high in a 12 box.
- The account menu is 228 wide, opens 4 below its button and lines up with the button's right edge. Below a line it has **Sign out…**, if integrated sign-in is on, and **Mog Station**.
- Dragging empty header space moves the window. A double click maximizes or restores it. In GPUI a right click opens the window menu, which Qt has no function for.
- Show the window buttons only where Aethergate draws its own title bar. Windows uses the system's.

## Title

The block is 231 high with the Dawntrail logo and starts at x 44. [Pictures](#pictures) lists what each slide shows.

| Element | Size | Style |
| --- | --- | --- |
| Logo, `dawntrail.png` | 380 × 190 | The image has clear margins, so it starts 26 to the left and 33.5 above the block. The subtitle starts 18.5 above its bottom |
| Title of the other pictures | Line height 58 | Noto Serif 46, `#FFFFFF`, soft shadow in the page color: 1 down, about 3 blur, 65% |
| Game logo for a custom picture | 288 × 90 | |
| Subtitle | Line height 40 | Noto Serif 30, `#FFFFFF`, same shadow |
| Learn More | 44 high, 9 below the subtitle | Roboto 16, `#FFFFFF`, 24 padding, corners 8. Fill `#0A0A0C` 70%, border `#FFFFFF` 70%. Hover fill `#2C2C31` |
| Slide dots | 7 across in 20 × 20 targets, 10 after Learn More | Current `#FFFFFF`, others `#8B8D95`, 1 px ring in the page color at 35%. Hover fills the target with `#FFFFFF` 20% |

Dots that find no room beside Learn More continue on the next line.

## News

- Panel: `#111113` 88%, border `#FFFFFF` 14%, corners 8, 18 padding on the sides and 5 at the bottom.
- Heading row: 45 high and a 1 px line in the border color. "News" is bold 21 in `#F4F4F5`. "View All" is 13 with a 10 px arrow, both in the accent. Hover underlines the words.
- Headline rows: 38 high with the same 1 px line between them.
- Category: 88 × 22, corners 4, text 12 in `#F4F4F5`, centered.
- Headline: 14 after the category, 14 px in `#F4F4F5`, one line that ends in "…". Date: 12 px in `#BCBCC2`, such as "Dec 25".
- Hover fills the row with `#2C2C31`, 7 wider than its content on both sides.

| Category | Fill |
| --- | --- |
| Notice, Topic | `#FFFFFF` 10%, or `#2A3C5A` in Light |
| Maintenance | `#6E3044` |
| Update | `#305636` |
| Event | `#553B70` |

Feed notices such as "Offline · Saved headlines" sit 12 after the "News" heading, 12 px in `#BCBCC2`. A failed refresh adds a **Retry** link. Without any headlines, center the notice in the panel and put Play Guide, Community and Store links along its bottom.

## Event tiles

- Ground `#0A0A0C`, corners 8, border `#323234` 50%. Hover border in the accent.
- The picture covers the tile inside its border, with a focus of 0.5, 0.2. Over it lies `#0A0A0C`, from 96% on the left to 25% on the right.
- Text starts at x 19. The label is 13 in `#F4F4F5` with a line height of 16. The title is Noto Serif bold 18 in `#FFFFFF` with a line height of 20 and at most two lines.
- Text starts at y 21 in a 100 high tile and at y 23 in a 128 high one: `(height - 60) / 2`, from 10 to 22, plus 1.
- Show the first two seasonal events on the Lodestone. With only one, put Crossroads before it. With none, show Crossroads, which has `dawntrail.jpg`, and Pictomancer.

## Launch block

| Element | Wide | Tall |
| --- | --- | --- |
| Version picker | 30 high, no backing | 44 high, `#111113` 87%, corners 8 |
| Gap to Play | 8 | 6 |
| Play | 300 × 88 | 300 × 88 |
| Links | 44 high | 46 high |

- Picker: Roboto 14 in `#F4F4F5` with the small caret, centered. Its menu is as wide as Play and opens 4 away from it, upward in the wide arrangement and downward in the tall one.
- Play: flat [accent](#accent), corners 8, "Play" in Roboto bold 34, `#141416`, 1.5 below the middle.
- While Play is unavailable, the button turns `#232327` with a `#323234` border and an 18 px label, such as "Play requested" or "Game running".
- Links: Manage Game, Integrity Check and Game Settings, 13 px in `#DEDEE1`. The first and last line up with Play's edges. Hover underlines them.

### Status, errors and sign-in

Everything here appears just above the picker, 8 apart, and grows upward. Nothing shows when the game is ready.

| Notice | Style |
| --- | --- |
| Launch progress and warnings | `#111113` 87%, corners 8, padding 12 and 8. Title 14 in `#F4F4F5`, details 12 in `#BCBCC2`, warnings in `#E8BC84` |
| Errors | `#3C232A`, corners 8, padding 12, text 13 in `#FFBAA7`, buttons below the text |
| Sign-in form and sign-out question | `#111113` 87%, corners 8, padding 16. It replaces the picker, Play and links, up to 352 wide against the right margin |
| Pinned character and world | Optional. `#111113` 96%, border `#323234`, corners 5 |

While a launch is under way, the version picker and account menu can't open and lose their carets. During integrated sign-in the links under Play disappear too, but their space stays reserved so Play doesn't move.

## Themes

| | Dark | Light | OLED Black |
| --- | --- | --- | --- |
| Page | `#111113` | `#F0EFE9` | `#000000` |
| Cards | `#18181B` | `#F9F8F3` | `#000000` |
| Buttons | `#232327` | `#ECECE7` | `#161616` |
| Hover | `#2C2C31` | `#E3EBEF` | `#272727` |
| Text | `#F4F4F5` | `#152639` | `#F4F4F4` |
| Muted text | `#BCBCC2` | `#4C5D70` | `#B8B8BE` |
| Lines and borders | `#323234` | `#A9AFB1` | `#414147` |
| News panel | `#111113` 88% | `#F6F5F0` 92% | `#000000` 92% |
| Lines and border of the News panel | `#FFFFFF` 14% | `#A9AFB1` 73% | `#414147` 73% |
| Labels on the accent | `#141416` | `#FFFFFF` | `#141416` |

- Themes have no accent of their own and don't tint the artwork. Each starts with the Dawntrail picture, which is also what **Theme default** shows.
- The links under Play are the text color blended 40% toward muted text.
- Text on the artwork keeps its Dark colors in every theme: the header, title and tiles.
- **Light** keeps `#111113` behind the artwork and its darkening. The artwork ends 8 above the panels and fades into the page over the last 10% of the window's height, or 24 in the tall arrangement, so no dark text lands on a half faded picture. The picture covers a box that is 1 / 0.96 times as high as the part that shows, because some have a copyright line printed along their bottom edge. Backings use `surface` at 94%. The tall arrangement also puts one behind the links under Play: 40 high, 6 below Play, 8 padding on the sides.

## Keyboard and tooltips

- Tab follows the reading order: tabs, account menu, window buttons, Learn More, slide dots, then News, tiles and the launch block. In the tall arrangement the launch block comes before News.
- Every control reserves a 1 px border for the focus, and the ring of a filled button lies outside it, so focus never moves anything.
- Slide dots, headlines, tiles and window buttons have tooltips. A headline's tooltip shows the full title and date.

## Additions to the mockups

- A maximize button, which makes the account plate 44 wider.
- Slide dots beside Learn More and the copyright credit in the bottom margin.
- Event pictures keep more of their top, so faces stay in view. The mockups center them.
- The artwork fades out completely at its bottom edge. The mockups leave a faint line there.

## Header and artwork on the other pages

Every page has Home's header, in the same place and at the same scale, so nothing moves when the player changes tabs. Home's artwork stays behind it: same picture, box, crop and slide, without scrolling. It is cut off sooner and gets different layers, from bottom to top:

| Layer | Dark themes | Light |
| --- | --- | --- |
| Darkening from the left, in the page color or in Light `#111113` | 90% up to `reach / 8`, then down to 0% at `reach` | same |
| Even darkening, in the same color | 30% | 45% |
| Fade into the page, 0% to 100% | From 20% of the header's height to half the window's height, or to 2.2 times the header's height if that is lower down | From the header's bottom edge, over the page's top margin or 20, whichever is less |

- `reach` is 80% of the window's width, or 1070 times the scale if that is more. It has to end well past the last tab, or a bright picture hides the label in a narrow window.
- The artwork ends where its fade does. In Light that is above the page's first line, so no dark text lands on a half faded picture.
- The page scrolls under the header's bottom edge. The list on the Character page has no fill, so the artwork continues behind it.

| At 1280 × 800 | Dark themes | Light |
| --- | --- | --- |
| Darkening from the left | x 134 to 1070 | same |
| Fade into the page | y 29 to 400 | y 144 to 164 |

## News, Patch Notes and Settings pages

These pages sit in the middle of the space beside the Play panel. They follow the interface size but not Home's scale. Cards are `#18181B` with a `#323234` border and corners 8.

| | News | Settings |
| --- | --- | --- |
| Width | Up to 1200 | One column up to 760 wide. With 1120 or more, two equal columns up to 1200 in total |
| Space between cards | 14 | 12 |
| Padding inside a card | 12 | 16 |

### News cards

- The promotions banner at the top is a quarter as high as the page is wide, from 224 to 300.
- Stories form a grid of one to three columns, each at least 280 wide.
- Stories with a Lodestone banner come first. It fills the top of the card at 720 × 188, scaled to the card's width. Keep its place with a `#232327` box while the pictures load.
- The other stories follow in the same grid under "Notices", without a picture.
- The text of a card is the category and the date in one row, then the full title 8 below, 14 px with a line height of 20. Break titles between words only. Hover fills the card with `#2C2C31`.
- World status shows up to four data centers side by side, each at least 210 wide.

### Patch Notes

- One card, up to 960 wide. Patches are rows 44 high between lines, sections inside a patch are rows 36 high in `#232327` with 6 between them. A sign at the end of a row points right, or down while it is open. An open row has the color of selected controls.
- Notes shorter than 8000 letters open with every section. In longer ones the player opens the sections.
- A section names the part that it belongs to after its title, 12 px in `#BCBCC2`. Its text is indented by 18 on both sides, and each list by another 18.
- Text is 13 with a line height of 20, remarks are 12 in `#BCBCC2`, changes semibold 15 and smaller titles semibold 13.
- Pictures are up to 530 wide. A 530 × 298 box in `#232327` keeps their place while they load.
- Tables show 20 rows and a button for the rest.

### Settings cards

- Left column: General, Appearance, Home artwork and Aethergate updates. Right column: play options and game folders. A single column shows them in the same order.
- The last row of Appearance [switches the interface](shared-core.md#switching-interfaces). Its label and hint are on the left and the two choices on the right, 300 wide together. Leave the row out if only one interface is installed.
- The three themes share a row, each with an 11 px circle in its page color after the name. **Theme default** and the seven pictures form two rows of four, or four rows of two in a column narrower than 560.
- Anything that is on or off is a 38 × 22 switch with a 14 knob at the end of its row, and the whole row flips it. On: the accent, knob `#141416`. Off: `#232327`, border `#323234`, knob `#BCBCC2`.
- The size bar is 6 high in a 32 high target. It is in the accent up to its knob and `#323234` after it. The knob is 18 across, also in the accent.
- Dragging shows the new percentage without applying it, and Esc cancels the drag. The arrow keys change the size by 5%. Home and End go to 70% and 100%.
