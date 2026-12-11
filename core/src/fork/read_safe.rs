//! The original's reading of a line's buttons (`ocr::text_with_icons`) kept from faults whatever boxes a reader gives
//! its words (see FORK.md: "قارئ النظام في منطقة التعليمات").
//!
//! The system's reader (Tesseract here, Windows' on the player's PC) can give a word a box as tall as the area it read,
//! or a pixel past its edge (`Ocr::recognize_with` adds one to each box). GTA VI's instructions area on Xbox is 65 px
//! high at 1080p: a line whose words came back about that tall, two of them a button's width apart, had the original
//! look for a button in that gap in a square 1.1 times the words' height — 66 px or more, past the area's bottom row —
//! and the reading thread ended on it (an index past the picture: the original checks the square's right edge only).
//! With PaddleOCR for the instructions (2.0.3's default in GTA VI) its words are as tall as their letters, and it never
//! came to that. The square is now looked in only where it fits, as on the right (ocr.rs, marked `fork`): a gap whose
//! button can't fit in the area is a plain space, as a gap with nothing drawn in it is.

#[cfg(test)]
mod tests {
    use crate::ocr::{text_with_icons, Crop, Word};

    /// A crop of the instructions' see-through dark ground with light blocks where the given words are (letters of a
    /// sort) and a light disc with a dark mark in each `buttons` square (x, y, side).
    fn line_crop(w: u32, h: u32, words: &[(u32, u32, u32, u32)], buttons: &[(u32, u32, u32)]) -> Crop {
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let mut v = 40u8;
                for &(wx, wy, ww, wh) in words {
                    if x >= wx && x < wx + ww && y >= wy && y < wy + wh && (x / 3 + y / 5) % 3 != 0 {
                        v = 235;
                    }
                }
                for &(bx, by, s) in buttons {
                    let (cx, cy, r) = (bx as f64 + s as f64 / 2.0, by as f64 + s as f64 / 2.0, s as f64 / 2.0);
                    let d = ((x as f64 + 0.5 - cx).powi(2) + (y as f64 + 0.5 - cy).powi(2)).sqrt();
                    if d <= r {
                        v = if d <= r / 3.0 { 20 } else { 245 };
                    }
                }
                rgba[i..i + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        Crop { w, h, rgba }
    }

    fn word(text: &str, rect: (u32, u32, u32, u32)) -> Word {
        Word { text: text.into(), rect, line: 0 }
    }

    #[test]
    fn fork_a_line_as_tall_as_the_instructions_area_with_a_button_wide_gap_is_read_without_a_fault() {
        // (1152 x 65: the instructions area at 1080p; words 62 px tall — the whole area, as the system's reader gave
        // them — with 100 px between: a button's width at that height, 1.1 x 62 = 68 px, past the area's 65 rows)
        for (h, wh) in [(65u32, 62u32), (65, 64), (65, 66), (60, 59), (40, 40)] {
            let rects = [(200, 0, 180, wh), (480, 0, 90, wh), (640, 1, 300, wh)];
            let c = line_crop(1152, h, &rects, &[(395, 5, 55)]);
            let ws = vec![word("Hold", rects[0]), word("to", rects[1]), word("aim.", rects[2])];
            let (text, icons, block) = text_with_icons(&c, &ws);
            // read: its words, and nothing cut past the area
            assert!(text.contains("Hold") && text.contains("aim."), "{h}/{wh}: {text}");
            let (bx, by, bw, bh) = block.expect("its block");
            assert!(bx < 1152 && by < h && bw > 0 && bh > 0, "{h}/{wh}: {:?}", block);
            assert!(icons.iter().all(|i| i.contains("data:image/png;base64,")), "{h}/{wh}");
        }
        // (the same gap where the button fits: found, as the original found it)
        let rects = [(200, 10, 180, 30), (480, 10, 90, 30), (640, 11, 300, 30)];
        let c = line_crop(1152, 65, &rects, &[(415, 9, 33)]);
        let ws = vec![word("Hold", rects[0]), word("to", rects[1]), word("aim.", rects[2])];
        let (text, icons, _) = text_with_icons(&c, &ws);
        assert_eq!((text.as_str(), icons.len()), ("Hold ⟦1⟧ to aim.", 1), "{text}");
    }

    /// Any boxes a reader gives a line's words — as tall as the area or taller, at its edges, a few pixels past them,
    /// misread buttons among them — read without a fault, on any picture under them.
    #[test]
    fn fork_the_buttons_of_a_line_are_looked_for_without_a_fault_whatever_boxes_its_words_have() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = |n: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n.max(1) as u64) as u32
        };
        let vocab = ["Hold", "to", "aim", "Press", "enter", "the", "vehicle.", "@", "©", "8", "R2", "LB", "e", "O", "x", "Il"];
        let sizes = [(1152u32, 65u32), (1152, 60), (1152, 59), (640, 40), (300, 24), (96, 16), (1920, 120), (24, 12)];
        let mut cases = 0;
        for round in 0..240 {
            let (w, h) = sizes[round % sizes.len()];
            // the words: a line or three, their heights from a third of the area to a bit over all of it
            let n = 1 + next(7);
            let mut rects = Vec::new();
            let mut ws = Vec::new();
            for k in 0..n {
                let wh = (h / 3 + next(h)).max(1);
                let ww = 4 + next(w / 3 + 1);
                // (mostly inside; some at the right or bottom edge, a pixel or a few past it)
                let (x, y) = match next(5) {
                    0 => (w.saturating_sub(ww) + next(6), next(h)),
                    1 => (next(w), h.saturating_sub(wh) + next(4)),
                    _ => (next(w.saturating_sub(ww).max(1)), next(h.saturating_sub(wh).max(1))),
                };
                rects.push((x, y, ww, wh));
                ws.push(Word { text: vocab[next(vocab.len() as u32) as usize].into(), rect: (x, y, ww, wh), line: k / 3 });
            }
            ws.sort_by_key(|w| (w.line, w.rect.0));
            let buttons: Vec<(u32, u32, u32)> = (0..next(3)).map(|_| (next(w), next(h), 4 + next(h))).collect();
            let c = line_crop(w, h, &rects, &buttons);
            let (_, _, block) = text_with_icons(&c, &ws);
            assert!(block.is_some(), "round {round}");
            cases += 1;
        }
        assert_eq!(cases, 240);
    }
}
