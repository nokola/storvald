//! The screens a page (`preview_page`) or a running program (`live_page`) is
//! tried on in a pane: a phone's and a tablet's, upright or on its side.

use turbodot::gogo::{Epx, SizeEpx};

use crate::settings::{PreviewOrientation, PreviewSize};

/// A phone's screen and a tablet's, held upright.
pub(crate) const PHONE: SizeEpx = SizeEpx { w: Epx(412.0), h: Epx(915.0) };
pub(crate) const TABLET: SizeEpx = SizeEpx { w: Epx(800.0), h: Epx(1280.0) };

/// The screen `size` is, held as `orientation` says: a phone's or a tablet's,
/// which on its side is a laptop's window. `None`: the pane (Fill).
///
/// Needed so what is made is tried at the sizes it is made for: it looks at the
/// screen's size, and a pane beside a file's text is a size of no screen.
pub(crate) fn screen_of(size: PreviewSize, orientation: PreviewOrientation) -> Option<SizeEpx> {
    let upright: SizeEpx = match size {
        PreviewSize::Fill => return None,
        PreviewSize::Phone => PHONE,
        PreviewSize::Tablet => TABLET,
    };
    Some(match orientation {
        PreviewOrientation::Portrait => upright,
        PreviewOrientation::Landscape => SizeEpx { w: upright.h, h: upright.w },
    })
}

/// How large a screen of `size` is drawn in a pane of `pane`, 1 for as large as
/// it is: made smaller to fit, never larger.
pub(crate) fn fit_in(pane: SizeEpx, size: SizeEpx) -> f32 {
    (pane.w / size.w).min(pane.h / size.h).min(1.0)
}

/// Lets the picks of a page's `choice size` (`fill`, `phone`, `tablet`) and
/// `choice orientation` (`portrait`, `landscape`) turn into the settings' and
/// back.
///
/// Needed because each page's file makes types of its own for its choices.
macro_rules! picks_are_settings {
    ($size:ident, $orientation:ident) => {
        impl From<crate::settings::PreviewSize> for $size {
            fn from(size: crate::settings::PreviewSize) -> $size {
                match size {
                    crate::settings::PreviewSize::Fill => $size::Fill,
                    crate::settings::PreviewSize::Phone => $size::Phone,
                    crate::settings::PreviewSize::Tablet => $size::Tablet,
                }
            }
        }

        impl From<$size> for crate::settings::PreviewSize {
            fn from(size: $size) -> crate::settings::PreviewSize {
                match size {
                    $size::Fill => crate::settings::PreviewSize::Fill,
                    $size::Phone => crate::settings::PreviewSize::Phone,
                    $size::Tablet => crate::settings::PreviewSize::Tablet,
                }
            }
        }

        impl From<crate::settings::PreviewOrientation> for $orientation {
            fn from(orientation: crate::settings::PreviewOrientation) -> $orientation {
                match orientation {
                    crate::settings::PreviewOrientation::Portrait => $orientation::Portrait,
                    crate::settings::PreviewOrientation::Landscape => $orientation::Landscape,
                }
            }
        }

        impl From<$orientation> for crate::settings::PreviewOrientation {
            fn from(orientation: $orientation) -> crate::settings::PreviewOrientation {
                match orientation {
                    $orientation::Portrait => crate::settings::PreviewOrientation::Portrait,
                    $orientation::Landscape => crate::settings::PreviewOrientation::Landscape,
                }
            }
        }
    };
}
pub(crate) use picks_are_settings;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_turns_and_fits_its_pane() {
        assert_eq!(screen_of(PreviewSize::Fill, PreviewOrientation::Landscape), None);
        assert_eq!(screen_of(PreviewSize::Phone, PreviewOrientation::Landscape), Some(SizeEpx::new(915.0, 412.0)));
        assert_eq!(fit_in(SizeEpx::new(1000.0, 457.5), PHONE), 0.5);
        assert_eq!(fit_in(SizeEpx::new(2000.0, 2000.0), TABLET), 1.0, "never larger than it is");
    }
}
