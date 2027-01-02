//! Every test file of this crate that needs no test program of its own,
//! as one test program: each file is a module here.
//!
//! Needed because cargo builds a test program for each file it finds in
//! `tests/`, and this crate has over a hundred: after a change in the
//! crate each one was linked again, and each one started on its own
//! (about 0.2 s a program on Windows, for tests that take 3 s in all).
//! One program links once and starts once.
//!
//! A new test file gets a `mod` line here. The files that stay programs
//! of their own are the `[[test]]` entries of `Cargo.toml`, which says
//! why for each. `every_test_file_is_built` fails for a file that is in
//! neither list: cargo finds no test file by itself any more
//! (`autotests = false`), so a file in neither list would never run.
//!
//! One file's tests: `cargo test -p gogo-ui --test suite touch_margin::`.

mod accent;
mod access;
mod actions_and_anims;
mod ad_banner;
mod anim_lanes;
mod arrangement_settled;
mod atlas;
mod autorepeat;
mod backdrop_signals;
mod bare_image_in_column;
mod baseline;
mod behavior_host;
mod behavior_slider;
mod behavior_toggle;
mod border_dash;
mod boxes_at;
mod brightness;
mod build_checks;
mod change_values;
mod check_look;
mod child_page;
mod choice_picks;
mod bullets;
mod code_blocks;
mod code_links;
mod completion;
mod diag_file;
mod divider;
mod document_edit;
mod document_text;
mod documents;
mod double_clicks;
mod draw_run;
mod draw_subtree;
mod draws_nothing;
mod drop_down;
mod embed_paths;
mod frame_road;
mod godot_anim;
mod godot_anim2_gradient;
mod godot_arrangement;
mod godot_choice;
mod godot_controls;
mod godot_focus;
mod godot_grid_tiles;
mod godot_hit_input;
mod godot_host;
mod godot_lang;
mod godot_minsize;
mod godot_placement;
mod godot_repeat_list;
mod godot_scroll_input;
mod godot_seat_pose;
mod godot_state;
mod godot_theme;
mod godot_visibility;
mod godot_widgets;
mod gradient_repeat;
mod handler_name;
mod image_window;
mod images_lint;
mod imported_files;
mod input_and_controls;
mod input_editing;
mod input_multiline;
mod input_text;
mod isolation;
mod kept_numbers;
mod kind_words;
mod layout_rules;
mod length_values;
mod lexer_letters;
mod line_boxes;
mod list_layout;
mod lists_and_items;
mod locale;
mod longer_texts;
mod less_motion;
mod link_focus;
mod markdown;
mod markdown_labels;
mod menu;
mod outline;
mod own_page_transitions;
mod page_block;
mod page_shared_item;
mod page_transition;
mod parity_batch1;
mod parity_batch2;
mod parity_batch3;
mod picture_anim;
mod pictures_in_text;
mod pivot;
mod placement_and_code_writes;
mod pointers;
mod popup;
mod port_batch1;
mod port_batch3;
mod port_batch4;
mod prop_transitions;
mod release;
mod reload;
mod reloader;
mod reloader_off;
mod reshape;
mod repeat_grow_keeps_radio_groups;
mod repeat_rows_keep_their_drivers;
mod repeat_rows_ride_their_parents_motion;
mod retained_change_lists;
mod retained_layout_pan_and_text;
mod retained_layout_reach;
mod own_widgets;
mod rich_sentences;
mod rich_text;
mod row_handlers;
mod row_height;
mod row_templates;
mod run_taps;
mod sample_rows;
mod scroll_bars;
mod splitter;
mod dock;
mod scroll_cross_axis;
mod scroll_into_view;
mod scrolled_boxes;
mod size_story;
mod states_themes_styles;
mod strings;
mod style_formats;
mod surface;
mod surface_keys;
mod tabs;
mod tabs_in_widgets;
mod toolbar;
mod tree;
mod task_boxes;
mod text_stretch_swing;
mod text_styles;
mod title_bar;
mod text_themes;
mod theme_color;
mod todo_bugs_image_center_parents;
mod todo_bugs_image_natural_height;
mod todo_bugs_motion_and_glide;
mod todo_bugs_seat_parent_walks;
mod touch_margin;
mod untranslated_check;
mod unused_keys;
mod whats_new_layout;
mod widget_anims;
mod widget_arrangements;
mod widget_code;
mod widget_keys;
mod widget_screen_pose;
mod written_names;
mod zoom;

/// Every `.rs` file in `tests/` is a module of this program or a test
/// program of its own in `Cargo.toml`.
///
/// Needed because a test file in neither place is never built, and its
/// tests pass by never running.
#[test]
fn every_test_file_is_built() {
    let folder: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests");
    let manifest: String = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).expect("Cargo.toml is read");
    let suite: &str = include_str!("suite.rs");
    let mut missing: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(folder).expect("tests/ is read") {
        let file: String = entry.expect("an entry of tests/").file_name().to_string_lossy().into_owned();
        let Some(name) = file.strip_suffix(".rs") else { continue };
        let is_module: bool = suite.lines().any(|line| line == format!("mod {name};"));
        let is_program: bool = manifest.lines().any(|line| line == format!("name = \"{name}\""));
        if !is_module && !is_program {
            missing.push(file);
        }
    }
    assert!(missing.is_empty(), "test files that no test program builds: {missing:?} - add `mod <name>;` to tests/suite.rs, or a `[[test]]` entry to Cargo.toml");
}
