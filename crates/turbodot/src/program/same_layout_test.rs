//! `Program` is the same bytes for each state (`crate::same_layout`).

use super::*;
use crate::same_layout::{assert_same_layout, assert_same_size};

#[test]
fn a_program_is_the_same_bytes_for_each_state() {
    assert_same_layout!(Program<A>, Program<A>, {
        app, languages, assets, platform, stack, objects, back_stack, cached, is_kind_checked, has_played_entrances, on_their_way, waiting_to_enter, shared_flights, pressed_at, nav, reload, tables, built_folder, page_folder, page_file_wake, has_symbol_font, is_screen_from_host, px_per_epx, mouse_buttons, mouse_at, captured, middle_drag, has_systems_title_bar, hover_events, size, pictures_to_release, arrived, layers, backdrop, backdrop_box, backdrop_hearer, is_backdrop_shown, parent_of, child_order, kept_key, is_asleep, opened_over, is_passed, to_arrive, is_box_hidden, sleeper_count, saved_asleep, code_pictures_to_release,
        #[cfg(feature = "live")] built,
        #[cfg(feature = "gpu")] pictures,
        #[cfg(feature = "gpu")] text_pictures_drawn,
        #[cfg(feature = "gpu")] warming,
        has_freed_a_page, has_depth_surface, edit_bar_page, posed, kept_off_screen, signals_to_hear, restorers, platform_asks, sound_asks, files_asks, updates, group_asks, facts, is_clock_from_host, is_screen_measured,
    });
    type PageBox<A> = Box<dyn PageObject<A>>;
    assert_same_size!(PageBox<A>);
    assert_same_size!(MakePage<A>);
    assert_same_size!(Request<A>);
    assert_same_layout!(Restorer<A>, Restorer<A>, { page_type, name, save, restore });
    assert_same_layout!(SaveHost<A>, SaveHost<'static, A>, { app, ui, device });
}
