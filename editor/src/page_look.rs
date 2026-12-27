//! How document pages are colored: White, Soft or Dark.
//!
//! Only what is on screen (and screenshots of it) changes; files never do.
//! The choice is separate from the app's theme and is remembered.

use std::{
    cell::RefCell,
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Weak,
        atomic::{AtomicU8, Ordering},
    },
};

use gpui::{ImageId, RenderImage, SharedString, Window};

use crate::i18n::MessageKey as M;
use crate::language::say;
use image::{Frame, RgbaImage};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PageLook {
    /// The document as its author made it.
    #[default]
    White,
    /// Dimmed warm paper with dark text.
    Soft,
    /// Dark paper with light text.
    Dark,
}

impl PageLook {
    pub(crate) const ALL: [Self; 3] = [Self::White, Self::Soft, Self::Dark];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::White => "White",
            Self::Soft => "Soft",
            Self::Dark => "Dark",
        }
    }

    /// The name shown, in the reader's language. `name` is what is saved.
    pub(crate) fn label(self) -> SharedString {
        say(match self {
            Self::White => M::ReaderWhite,
            Self::Soft => M::ReaderSoft,
            Self::Dark => M::CommonThemeDark,
        })
    }

    pub(crate) fn paper(self) -> u32 {
        match self {
            Self::White => 0xffffff,
            Self::Soft => 0xd9d0bf,
            // The dark theme's card, a step above the window behind the page.
            Self::Dark => 0x3a322c,
        }
    }

    fn ink(self) -> u32 {
        match self {
            Self::White => 0x000000,
            Self::Soft => 0x2b241e,
            Self::Dark => 0xece5d8,
        }
    }

    /// Recolors four-byte pixels in place; `bgra` says which end red is at.
    ///
    /// Soft keeps light and shade where they are, so photos stay photos. Dark
    /// turns lightness around and keeps each color's hue.
    pub(crate) fn recolor(self, pixels: &mut [u8], bgra: bool) {
        if self == Self::White {
            return;
        }
        let part = |color: u32, shift: u32| ((color >> shift) & 0xff) as i32;
        let channels = |color| [part(color, 16), part(color, 8), part(color, 0)];
        let (paper, ink) = (channels(self.paper()), channels(self.ink()));
        let (red, blue) = if bgra { (2, 0) } else { (0, 2) };
        for pixel in pixels.chunks_exact_mut(4) {
            let rgb = [pixel[red], pixel[1], pixel[blue]].map(i32::from);
            let middle = (rgb[0].max(rgb[1]).max(rgb[2]) + rgb[0].min(rgb[1]).min(rgb[2])) / 2;
            let out: [u8; 3] = std::array::from_fn(|i| {
                let value = if self == Self::Soft {
                    ink[i] + (paper[i] - ink[i]) * rgb[i] / 255
                } else {
                    ink[i] + (paper[i] - ink[i]) * middle / 255 + rgb[i] - middle
                };
                value.clamp(0, 255) as u8
            });
            pixel[red] = out[0];
            pixel[1] = out[1];
            pixel[blue] = out[2];
        }
    }
}

/// The remembered choice; 0 is none yet, else one past the index in `ALL`.
static CHOSEN: AtomicU8 = AtomicU8::new(0);

fn file() -> Option<PathBuf> {
    crate::library::user_folder("XDG_DATA_HOME", ".local/share").map(|folder| folder.join("page"))
}

/// Reads the remembered choice. Called once as the reader starts.
pub(crate) fn load() {
    let saved = file().and_then(|file| std::fs::read_to_string(file).ok());
    let index = saved.and_then(|name| {
        PageLook::ALL
            .iter()
            .position(|look| look.name() == name.trim())
    });
    CHOSEN.store(index.map_or(0, |i| i as u8 + 1), Ordering::Relaxed);
}

/// Picks a look and remembers it. A choice that cannot be saved lasts until the
/// reader closes.
pub(crate) fn choose(look: PageLook) {
    let index = PageLook::ALL.iter().position(|other| *other == look);
    CHOSEN.store(index.map_or(0, |i| i as u8 + 1), Ordering::Relaxed);
    let Some(file) = file() else { return };
    let saved = file
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&file, look.name()));
    if let Err(error) = saved {
        eprintln!("Bluefox could not save the page color: {error}");
    }
}

/// The look to use: the chosen one, or else Soft in the dark and White otherwise.
pub(crate) fn current(dark_app: bool) -> PageLook {
    let chosen = usize::from(CHOSEN.load(Ordering::Relaxed));
    match chosen.checked_sub(1).and_then(|i| PageLook::ALL.get(i)) {
        Some(look) => *look,
        None if dark_app => PageLook::Soft,
        None => PageLook::White,
    }
}

#[derive(Default)]
struct Cache {
    /// Each twin, and the drawing it was made from while that still exists.
    images: HashMap<(ImageId, PageLook), (Weak<RenderImage>, Arc<RenderImage>)>,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::default();
}

/// A page drawing in the given look, made once.
pub(crate) fn twin(image: &Arc<RenderImage>, look: PageLook) -> Arc<RenderImage> {
    if look == PageLook::White {
        return image.clone();
    }
    CACHE.with_borrow_mut(|cache| {
        let key = (image.id, look);
        if let Some((_, twin)) = cache.images.get(&key) {
            return twin.clone();
        }
        let size = image.size(0);
        let made = image.as_bytes(0).and_then(|bytes| {
            let mut pixels = bytes.to_vec();
            look.recolor(&mut pixels, true);
            RgbaImage::from_raw(size.width.0 as u32, size.height.0 as u32, pixels)
        });
        let Some(made) = made else {
            return image.clone();
        };
        let twin = Arc::new(RenderImage::new([Frame::new(made)]));
        cache
            .images
            .insert(key, (Arc::downgrade(image), twin.clone()));
        twin
    })
}

/// Frees the twins whose drawings are gone.
pub(crate) fn sweep(window: &mut Window) {
    CACHE.with_borrow_mut(|cache| {
        cache.images.retain(|_, (drawing, twin)| {
            let keep = drawing.strong_count() > 0;
            if !keep {
                let _ = window.drop_image(twin.clone());
            }
            keep
        });
    });
}

#[cfg(test)]
mod tests {
    use super::PageLook;

    fn shown(look: PageLook) -> [u8; 12] {
        let mut pixels = [255, 255, 255, 255, 0, 0, 0, 255, 200, 30, 30, 9];
        look.recolor(&mut pixels, false);
        pixels
    }

    #[test]
    fn white_changes_nothing() {
        assert_eq!(&shown(PageLook::White)[0..4], &[255; 4]);
    }

    #[test]
    fn soft_dims_the_paper_and_keeps_shade_where_it_is() {
        let pixels = shown(PageLook::Soft);
        assert_eq!(&pixels[0..4], &[0xd9, 0xd0, 0xbf, 255]);
        assert_eq!(&pixels[4..8], &[0x2b, 0x24, 0x1e, 255]);
        assert!(pixels[8] > pixels[9] && pixels[8] > pixels[10], "still red");
    }

    #[test]
    fn dark_swaps_paper_and_ink_and_keeps_hue_and_alpha() {
        let pixels = shown(PageLook::Dark);
        assert_eq!(&pixels[0..4], &[0x3a, 0x32, 0x2c, 255]);
        assert_eq!(&pixels[4..8], &[0xec, 0xe5, 0xd8, 255]);
        assert!(pixels[8] > pixels[9] && pixels[8] > pixels[10], "still red");
        assert_eq!(pixels[11], 9);
    }
}
