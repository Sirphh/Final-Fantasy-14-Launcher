# Home screen design

Sizes and colors of the Home screen, which are the same in both interfaces. The header is the same on every page. The last two sections cover what the other pages do with the artwork, and the News and Settings pages.

| | GPUI, in `apps/gpui/src` | Qt, in `apps/qml/ui` |
| --- | --- | --- |
| Header and Home | `ui/header.rs`, `ui/home.rs`, `ui/news.rs`, `ui/launch.rs` | `Header.qml`, `Home.qml`, `HomeTitle.qml`, `NewsPanel.qml`, `EventTile.qml`, `LaunchBlock.qml` |
| Formulas | `ui/home.rs` | `Geometry.qml` |
| Artwork | `artwork.rs` | `Backdrop.qml` |
| Colors | `theme.rs` | `Themes.qml` |
| Interface size | `zoom.rs` | `Main.qml`, `SizeBar.qml` |

| Full window, 1280 × 800 | Half screen, 960 × 1080 |
| --- | --- |
| ![Home in a full window](home.png) | ![Home in half a screen](home-half.png) |

All numbers are logical pixels at scale 1. Positions start at the window's top left corner, and rectangles read as x, y, width × height. A percentage after a color is its opacity. Colors belong to the Dark theme unless a section says otherwise.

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
| Slogan line | 44, 365, height 40 | 44, 572, height 40 |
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

`tural.jpg` fills the window's width and covers its box without distortion. Two layers sit on top, both in the page color `#0B0F18`:

| | Wide | Tall |
| --- | --- | --- |
| Bottom edge of the artwork | 90% of the height | 72.2% of the height |
| Fade into the page, 0% to 100% | from 50% of the height to the bottom edge | from 45% of the height to the bottom edge |
| Darkening behind the tabs | 95% at the top, 78% at 19% of the height | same |
| End of the darkening | 0% at 34% of the height | same |

The 78% stop never sits higher than 4 below the header.

When a window crops a picture, the focus decides what stays: `x = (box width - picture width) * focus x`, and the same for y.

| Picture | Focus x, y | Width in the wide arrangement | Width in the tall arrangement |
| --- | --- | --- | --- |
| Dawntrail | 0.72, 0.22 | 100% | 100% |
| Endwalker, Shadowbringers | 0.5, 0.09 | Right 65% | Right 104% |
| Custom, landscape | 0.5, 0.5 | 100% | 100% |
| Custom, portrait | 0.5, 0.15 | Right 55% | 100% |

- Cut 1088 px off the left of `endwalker.jpg` and 1040 px off `shadowbringers.jpg` first. The originals have a title printed there. The extra 4% hides the last of it.
- Art narrower than the window blends into the page color over the left 45% of its own width.
- Themes tint the artwork with `artwork_tint` in `apps/gpui/src/theme.rs`. Dark has no tint.
- Slides cross-fade over 700 ms. Rotation is optional and changes the slide every 30 seconds.

The copyright credit "© SQUARE ENIX" is 10 px in `#ADB5C8`, against the right margin and 8 above the bottom of the page.

## Fonts

Roboto for all interface text and Noto Serif for "Aethergate", the title and the tile titles. Where they aren't installed, use Noto Sans and Liberation Serif on Linux, and Segoe UI and Georgia on Windows. Check for the font first, because the system's own substitute can have different widths.

## Header

| Element | Position and size | Style |
| --- | --- | --- |
| Game logo, `ffxiv-online.png` | 32, 16, 232 × 72.5 | |
| Divider | 286, 28, 1 × 44 | `#FFFFFF` 22% |
| Crystal, `crystal.png` | 311.5, 35.5, 27 × 27 | |
| "Aethergate" | 351, 34, line height 32 | Noto Serif 23, `#F3F5FB` |
| Tabs | From 32, 96, height 48 | Roboto 17, 22 padding on each side, no gap |
| Active tab | | Bold, `#FFFFFF` |
| Other tabs | | Regular, `#D3D6E3`. Hover fill `#FFFFFF` 9% |
| Underline | Bottom of the header, 3 high, as wide as the tab | `#75C7FF`, top corners rounded by 2 |
| Account and window buttons | 16 from the top and right, 44 high | One plate, `#0B0F18` 78%, corners 8 |
| Account label | 16 from the plate's left edge | Roboto 14, `#FFFFFF`, with the small caret |
| Minimize, maximize, close | 44 × 44 each | `#F3F5FB` lines, 1.8 wide, in a 23 box. Hover: `#F3F5FB` 14%, close `#B23643` |

- Tab labels sit 1 below the middle of the tab.
- The regular label sets a tab's width. The bold one is centered in the same space, so the tabs never move.
- The caret is a filled triangle about 4 wide and 3 high in a 12 box.
- The account menu is 228 wide, opens 4 below its button and lines up with the button's right edge. Below a line it has **Sign out…**, if integrated sign-in is on, and **Mog Station**.
- Dragging empty header space moves the window. A double click maximizes or restores it. In GPUI a right click opens the window menu, which Qt has no function for.
- Show the window buttons only where Aethergate draws its own title bar. Windows uses the system's.

## Expansion title

The block is 231 high and starts at x 44.

| Element | Size | Style |
| --- | --- | --- |
| Logo, `dawntrail.png` | 380 × 190 | The image has clear margins, so it starts 26 to the left and 33.5 above the block. The slogan starts 18.5 above its bottom |
| Slogan | Line height 40 | Noto Serif 30, `#F3F5FB`, soft shadow in the page color: 1 down, about 3 blur, 65% |
| Learn More | 44 high, 9 below the slogan | Roboto 16, `#FFF5E2`, 24 padding, corners 8. Fill `#141723` 73%, border `#E5CDA4` 78%. Hover fill `#303349` |
| Slide dots | 7 across in 20 × 20 targets, 10 after Learn More | Current `#FFFFFF`, others `#878990`, 1 px ring in the page color at 35%. Hover fills the target with `#FFFFFF` 20% |

| Slide | Heading | Slogan |
| --- | --- | --- |
| Dawntrail | The logo above | Journey to Tural |
| Endwalker | "Endwalker" in Noto Serif 46, line height 58, `#FFEBC2` | Beyond the Final Days |
| Shadowbringers | "Shadowbringers", same style | Become the Warrior of Darkness |
| Custom image | Game logo, 288 × 90 | Explore Eorzea |

## News

- Panel: `#131822` 92%, border `#303849` 73%, corners 8, 18 padding on the sides and 5 at the bottom.
- Heading row: 45 high and a 1 px line in the border color. "News" is bold 21 in `#F3F5FB`. "View All" is 13 with a 10 px arrow, both `#98CEFF`. Hover underlines the words.
- Headline rows: 38 high with the same 1 px line between them.
- Category: 88 × 22, corners 4, text 12 in `#F3F5FB`, centered.
- Headline: 14 after the category, 14 px in `#F3F5FB`, one line that ends in "…". Date: 12 px in `#ADB5C8`, such as "Dec 25".
- Hover fills the row with `#293247`, 7 wider than its content on both sides.

| Category | Fill |
| --- | --- |
| Notice, Topic | `#2A3C5A` |
| Maintenance | `#6E3044` |
| Update | `#305636` |
| Event | `#553B70` |

Feed notices such as "Offline · Saved headlines" sit 12 after the "News" heading, 12 px in `#ADB5C8`. A failed refresh adds a **Retry** link. Without any headlines, center the notice in the panel and put Play Guide, Community and Store links along its bottom.

## Event tiles

- Ground `#0A0F19`, corners 8, border `#303849` 50%. Hover border `#98CEFF`.
- The picture covers the tile inside its border, with a focus of 0.5, 0.2. Over it lies `#0A0F19`, from 96% on the left to 25% on the right.
- Text starts at x 19. The label is 13 with a line height of 16. The title is Noto Serif bold 18 with a line height of 20 and at most two lines. Both are `#F3F5FB`.
- Text starts at y 21 in a 100 high tile and at y 23 in a 128 high one: `(height - 60) / 2`, from 10 to 22, plus 1.
- Show the first two seasonal events on the Lodestone. With only one, put Crossroads before it. With none, show Crossroads and Pictomancer.

## Launch block

| Element | Wide | Tall |
| --- | --- | --- |
| Version picker | 30 high, no backing | 44 high, `#0B0F18` 87%, corners 8 |
| Gap to Play | 8 | 6 |
| Play | 300 × 88 | 300 × 88 |
| Links | 44 high | 46 high |

- Picker: Roboto 14 in `#F3F5FB` with the small caret, centered. Its menu is as wide as Play and opens 4 away from it, upward in the wide arrangement and downward in the tall one.
- Play: flat `#1D63C4`, border `#75C7FF`, corners 8, "Play" in Roboto bold 34, `#FFFFFF`, 1.5 below the middle. Hover fill `#247CE9`, focus border `#FFFFFF`.
- While Play is unavailable, the button turns `#1E2535` with a `#303849` border and an 18 px label, such as "Play requested" or "Game running".
- Links: Manage Game, Integrity Check and Game Settings, 13 px in `#D7DBE7`. The first and last line up with Play's edges. Hover underlines them.

### Status, errors and sign-in

Everything here appears just above the picker, 8 apart, and grows upward. Nothing shows when the game is ready.

| Notice | Style |
| --- | --- |
| Launch progress and warnings | `#0B0F18` 87%, corners 8, padding 12 and 8. Title 14 in `#F3F5FB`, details 12 in `#ADB5C8`, warnings in `#E8BC84` |
| Errors | `#3C232A`, corners 8, padding 12, text 13 in `#FFBAA7`, buttons below the text |
| Sign-in form and sign-out question | `#0B0F18` 87%, corners 8, padding 16. It replaces the picker, Play and links, up to 352 wide against the right margin |
| Pinned character and world | Optional. `#0B0F18` 96%, border `#303849`, corners 5 |

While a launch is under way, the version picker and account menu can't open and lose their carets. During integrated sign-in the links under Play disappear too, but their space stays reserved so Play doesn't move.

## Themes

| Theme | Page | Text | Muted text | Lines | Tab underline | Links | Play | Play border | Play label |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Dark | `#0B0F18` | `#F3F5FB` | `#ADB5C8` | `#303849` | `#75C7FF` | `#98CEFF` | `#1D63C4` | `#75C7FF` | `#FFFFFF` |
| Light | `#F0EFE9` | `#152639` | `#4C5D70` | `#A9AFB1` | `#75C7FF` | `#235B7D` | `#D9B67A` | `#795A2A` | `#241912` |
| OLED Black | `#000000` | `#F4F4F4` | `#B8B8BE` | `#414147` | `#D3D5DD` | `#DDDFE7` | `#C6CAD4` | `#F5F7FF` | `#111216` |
| Deep Blue | `#081424` | `#E8F4FF` | `#B0C9DF` | `#355675` | `#8DC6FF` | `#A7D8FF` | `#7DBAF3` | `#BFEEFF` | `#0B2036` |
| Emerald Green | `#071A16` | `#E8F7EF` | `#B0CEBF` | `#386052` | `#83E4B5` | `#9BECC8` | `#6FD5A3` | `#C1FFE0` | `#0B251B` |
| Vibrant Orange | `#22130D` | `#FFF0E4` | `#E0BEA8` | `#77523D` | `#FFB475` | `#FFC892` | `#FF9D5E` | `#FFDFAF` | `#341708` |
| Amethyst | `#191125` | `#F5EDFF` | `#CAB9DC` | `#65527B` | `#D0AEFA` | `#E2C7FF` | `#BB97EC` | `#F3DDFF` | `#221331` |
| Crimson | `#221017` | `#FFEDF0` | `#E0B8C1` | `#744853` | `#FFA7B5` | `#FFBDC9` | `#F091A6` | `#FFD8E2` | `#340F1D` |

- The News fill is the page color blended 72% toward the theme's `surface`. The links under Play are the text color blended 40% toward muted text.
- Text on the artwork keeps its Dark colors in every theme: the header, title and tiles.
- **Light** keeps `#0B0F18` behind the artwork and its darkening. The artwork ends 8 above the panels and fades into the page over the last 10% of the window's height, or 24 in the tall arrangement, so no dark text lands on a half faded picture. Backings use `surface` at 94%. The tall arrangement also puts one behind the links under Play: 40 high, 6 below Play, 8 padding on the sides.

## Keyboard and tooltips

- Tab follows the reading order: tabs, account menu, window buttons, Learn More, slide dots, then News, tiles and the launch block. In the tall arrangement the launch block comes before News.
- Every control reserves a 1 px border for the focus ring, `#B3E6FF` in Dark, so focus never moves anything.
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
| Darkening from the left, in the page color or in Light `#0B0F18` | 90% up to `reach / 8`, then down to 0% at `reach` | same |
| Even darkening, in the same color | 30% | 45% |
| Fade into the page, 0% to 100% | From 20% of the header's height to half the window's height, or to 2.2 times the header's height if that is lower down | From the header's bottom edge, over the page's top margin or 20, whichever is less |

- `reach` is 80% of the window's width, or 1070 times the scale if that is more. It has to end well past the last tab, or a bright picture hides the label in a narrow window.
- The artwork ends where its fade does. In Light that is above the page's first line, so no dark text lands on a half faded picture.
- The page scrolls under the header's bottom edge. The list on the Character page has no fill, so the artwork continues behind it.

| At 1280 × 800 | Dark themes | Light |
| --- | --- | --- |
| Darkening from the left | x 134 to 1070 | same |
| Fade into the page | y 29 to 400 | y 144 to 164 |

## News and Settings pages

Both pages sit in the middle of the space beside the Play panel. They follow the interface size but not Home's scale. Cards are `#161B26` with a `#303849` border and corners 8.

| | News | Settings |
| --- | --- | --- |
| Width | Up to 1200 | One column up to 760 wide. With 1120 or more, two equal columns up to 1200 in total |
| Space between cards | 14 | 12 |
| Padding inside a card | 12 | 16 |

### News cards

- The promotions banner at the top is a quarter as high as the page is wide, from 224 to 300.
- Stories form a grid of one to three columns, each at least 280 wide.
- Stories with a Lodestone banner come first. It fills the top of the card at 720 × 188, scaled to the card's width. Keep its place with a `#1E2535` box while the pictures load.
- The other stories follow in the same grid under "Notices", without a picture.
- The text of a card is the category and the date in one row, then the full title 8 below, 14 px with a line height of 20. Break titles between words only. Hover fills the card with `#293247`.
- World status shows up to four data centers side by side, each at least 210 wide.

### Settings cards

- Left column: General, Appearance, Home artwork and Aethergate updates. Right column: play options and game folders. A single column shows them in the same order.
- The last row of Appearance [switches the interface](shared-core.md#switching-interfaces). Its label and hint are on the left and the two choices on the right, 300 wide together. Leave the row out if only one interface is installed.
- Anything that is on or off is a 38 × 22 switch with a 14 knob at the end of its row, and the whole row flips it. On: `#1D63C4`, border `#75C7FF`, knob `#FFFFFF`. Off: `#1E2535`, border `#303849`, knob `#ADB5C8`.
- The size bar is 6 high in a 32 high target. Its knob is 18 across, `#1D63C4` with a 2 px `#75C7FF` border. The bar is `#1D63C4` up to the knob and `#303849` after it.
- Dragging shows the new percentage without applying it, and Esc cancels the drag. The arrow keys change the size by 5%. Home and End go to 70% and 100%.
