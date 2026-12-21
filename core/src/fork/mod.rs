//! The Xbox fork's own additions (see FORK.md at the top of the repository).
//!
//! Everything here is new code kept out of the original files, so updates from the original app merge
//! without conflicts; the original files only call into it from small hooks marked `// fork:`. None of
//! it changes how the app reads, translates or shows anything unless a switch in `fork-settings.json`
//! turns it on (all switches are off by default, but the Xbox prompts' and the vehicle card's: on, they act only with
//! the Xbox layer's own switch on).
//!
//! - `settings`: the fork's switches (`fork-settings.json` in the app's data folder);
//! - `linelog`: the per-line measurement log (Phase 0.1): what happened to each line read, and why a
//!   line was lost when it was;
//! - `tv_timing`: when a TV was sent a line and when it drew it (Phase 0.4);
//! - `cpu`: how much of the CPU this app and the whole system use (the log's per-second readings, for
//!   the timing settings' calibration, Phase 0.6);
//! - `timeline`: each line's timeline for the log (its English appearing and going between two frames, its
//!   OCR blinks, text on screen nothing was read of);
//! - `advise`: the log's analyzer (sync, lines lost, misreadings, flicker, and advice on the five timing
//!   settings, with how sure it is);
//! - `presence`: text in an area from its pixels only (the log's unread-text finder: a line on screen the
//!   OCR read nothing of, an OCR blink told from the text going);
//! On this copy of 2.0.3 (FORK.md, "الانتقال إلى 2.0.3"), the parts below come back phase by phase, each re-made
//! for 2.0.3's own reading (its pages, its phone read whole, its buttons page) and proven against it first (the game's
//! pages on Xbox with `page_keep` and `tv_levels`: phase 2; the phone: 3; the prompts and the card: 4); until then
//! their switches stay in fork-settings.json as the player set them, and do nothing:
//! - `xbox_pages`: the game's pages on Xbox (its layer over the game's pages script, while the picture comes
//!   from an Xbox and its switch is on);
//! - `page_keep`: on Xbox, a followed page's title, tabs and buttons kept from one read to the next while
//!   their picture is the same (the original's own rule for the page's lines);
//! - `page_cards`: on Xbox, a followed page's cards (the map's objective card, the place's box) watched as its lines
//!   are: a card whose picture changed has the page read again at once (what's shown stays until that read replaces it);
//! - `page_follow`: on Xbox, a followed page read slowly (PaddleOCR): not read again for its picture moving or the 3 s
//!   alone that soon after a slow read; a read of it watched on each frame the capture takes, the page taken off the TV
//!   the moment it closes (the read's rest skipped, its result dropped), put back if the script says it's still up;
//! - `phone_fix`: the phone on Xbox, over 2.0.3's own (read whole): "BACK" alone a phone only of a light shaped like a
//!   phone's screen; a message's notice as narrow as its words; a map pin's card under the chat's bar; the chat's
//!   picture and name on the TV, its bubbles clear of the dialogue and whole (with web/common.js);
//! - `hud`: this copy's own overlays on Xbox beside the subtitles: the prompts in the scene ("Ⓨ ⋮ FRIDGE"), a
//!   vehicle's card (dark or light, one row or several, each of its pages), and the bottom right's prompts as 1.6.5 read
//!   them, drawn only when the buttons page shows none;
//! - `help_fix`: GTA VI's help box on Xbox known by its letters, not the scene under it: read once, in its own rows,
//!   its translation up while its letters are there and off with them; a box read before known again at once;
//! - `read_safe`: the original's reading of a line's buttons (`ocr::text_with_icons`) without a fault whatever boxes the
//!   system's reader gives its words (a button's square in a gap looked in only where it fits in the area);
//! - `contain`: this copy's parts on the reading's path held apart from it (a fault in one turns that part off for the
//!   session, logged; the original's reading goes on);
//! - `xbox_icons`: Xbox's button icons as the game draws them (a light shape in a black outline: a disc, a held one's
//!   ring, a bumper, the D-pad), and the prompts they make with the words beside them, for the layer's buttons page and
//!   the prompts over the scene;
//! - `quick_clear`: a subtitle's Arabic gone with its English on an Xbox (Clear after itself, not the original's 250 ms
//!   floor), on by default, with its switch;
//! - `subs_first`: the subtitles read first on each frame on an Xbox, before the pages, the phone and the help box (none
//!   while a page is up), off by default, with its switch;
//! - `garbled`: a subtitle's misreading on an Xbox ("staff Men be Hey no": its name, marks and first word lost, the
//!   reader not sure of it, the memory not knowing it) left out as a reading of no words, on by default, with its switch;
//! - `stack_top`: a stacked subtitle block a line of which left a new block on an Xbox, not the block still up by the
//!   original's rules (its top speaker's name faded out: 12-18's 274; a word not read: its 169), on by default, with its
//!   switch;
//! - `reading_hold`: a subtitle's Arabic up for its reading time on an Xbox once its English left with nothing in its
//!   place (at most 1.5 s after it; the next line and a page as before), with its switch;
//! - `evidence`: evidence for the field tests (the state each TV is sent, a page's checks, the phone's pieces
//!   as read, in the measurement log; a moment marked, its frames and states saved by the app).

pub mod advise;
pub mod contain;
pub mod cpu;
pub mod evidence;
pub mod garbled;
pub mod help_fix;
pub mod hud;
pub mod linelog;
pub mod page_cards;
pub mod page_follow;
pub mod page_keep;
pub mod phone_fix;
pub mod presence;
pub mod quick_clear;
pub mod read_safe;
pub mod reading_hold;
pub mod settings;
pub mod stack_top;
pub mod subs_first;
pub mod timeline;
pub mod tv_levels;
pub mod tv_timing;
pub mod xbox_icons;
pub mod xbox_pages;
