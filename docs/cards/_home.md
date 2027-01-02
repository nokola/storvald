A `.gogo` file says what is on a page. Each line is a box; the boxes in it stand between `{` and `}`, and `word=value` says how it looks and what it does.

- [How do I…?](docs:questions) Answers with code to copy.
- Whole pages to start from: [a main menu](docs:_example-mainmenu), [a page with side panes](docs:_example-applayout), [a settings form](docs:_example-settings), [a toolbar over a canvas](docs:_example-toolbar).
- [What can stand after `=`](docs:_values), [states and events](docs:_events), [names of boxes](docs:_naming), [looks with a name](docs:_styleref), [keyboard and screen readers](docs:_accessibility).

## Place boxes

- `View`
- `Column`
- `Row`
- `Layers`
- `Panel`
- `Scroll`
- `Grid`
- `row`
- `skip`
- `Tiles`
- `Flow`
- `gap`

## Show something

- `Label`
- `Run`
- `Document`
- `CodeLines`
- `Image`
- `Rectangle`
- `Circle`
- `Arc`
- `Gradient`
- `Divider`
- `ProgressBar`
- `Surface`

## Press, type and pick

- `Button`
- `Input`
- `Check`
- `Toggle`
- `OnOffSwitch`
- `Slider`
- `choice`
- `Radio`
- `DropDown`

## Lists

- `repeat`
- `List`
- `ListItem`
- `Tree`
- `TreeItem`
- `Tabs`
- `Tab`
- `template`
- `empty`

## Over the page and beside it

- `Popup`
- `FindBar`
- `Menu`
- `MenuItem`
- `Toolbar`
- `TitleBar`
- `WindowButton`
- `Splitter`
- `Dock`
- `Pane`
- `PaneTabs`
- `ChildPage`
- `backdrop`
- `AdBanner`

## One look for many boxes

- `theme`
- `style`
- `text_theme`
- `uses`
- `atlas`
- `slice`

## Change when something happens

- `when`
- `transition`
- `arrangement`
- `seat`

`when` goes by one of these: `hovered`, `held`, `focused`, `focus_within`, `selected`, `disabled`, `opened`, `leaf`, `menu_opened`, `maximized`, `screen.portrait`, `screen.landscape`, `screen.lotsOfSpace`. A `transition` also by `any` and `base`.

## Move

- `anim`
- `then`
- `and`
- `key`
- `each`
- `page_transition`
- `forward_enter`
- `forward_exit`
- `back_exit`
- `back_enter`

What a step of an anim says: `from=`, `to=`, `duration=`, `easing=`, `delay=`, `offset=`, `after=`, `autoreverse=`, `anim=`, `t=`, `v=`, `jump=`, `exponent=`, `amplitude=`, `bounces=`, `bounciness=`, `oscillations=`, `springiness=`, `bounce=`.

What a `page_transition` says: `order=`, `stagger_by=`, `stagger_max_total=`, `pressed_item=`, `pivot_page=`, `pivot_item=`, `pivot_depth=`, `back_side=`, `every_other_item=`, `field_of_view=`, `duration_each=`, `wait_for_completion=`.

## Make a box of your own

- `widget`
- `slot`
- `signal`
- `state`
- `state_builtin`
- `keys`
- `behavior`
- `code`
- `layout`
- `page`
- `allow`

## Properties

- **Size**: `width=`, `height=`, `size=`, `min_width=`, `min_height=`, `min_size=`, `max_width=`, `max_height=`, `aspect=`
- **Place**: `halign=`, `valign=`, `margin=`, `padding=`, `spacing=`, `orientation=`, `overlay=`, `side=`, `align=`, `allow=`, `seat=`
- **Look**: `background=`, `color=`, `color.a=`, `opacity=`, `brightness=`, `visibility=`, `corner_radius=`, `border_thickness=`, `border_color=`, `border_dash=`, `outline_thickness=`, `outline_color=`, `clip_contents=`
- **Text**: `text=`, `font=`, `font_size=`, `letter_spacing=`, `font_color=`, `bold=`, `italic=`, `underline=`, `wrap=`, `clip_text=`, `text_fit=`, `text_flip=`, `horizontal_alignment=`, `vertical_alignment=`, `text_theme=`, `url=`
- **Pictures**: `source=`, `fit=`, `window=`, `sampling=`, `loading=`, `release=`, `is_playing=`
- **Shapes**: `sweep=`, `thickness=`, `dash=`, `stops=`, `fill=`, `angle=`, `repeat=`
- **Turn, move, grow**: `scale=`, `scale.x=`, `scale.y=`, `rotate=`, `translate.x=`, `translate.y=`, `translate.z` in an anim, `pivot=`, `reveal_x=`, `reveal_y=`, `zoom=`
- **Values and picks**: `value=`, `min=`, `max=`, `step=`, `selected=`, `toggle=`, `select=`, `disabled=`, `disabled_opacity=`, `automatic=`
- **Press and keys**: `interactive=`, `touch_margin=`, `touch_target=`, `tap_pulse=`, `press_tilt=`, `mouse_buttons=`, `keyboard_target=`, `keys=`, `autorepeat_after_sec=`, `autorepeat_per_sec=`, `autorepeat_speed_up_sec=`, `accessibility_name=`
- **Fields and long texts**: `placeholder_text=`, `max_length=`, `multiline=`, `commit_on_enter=`, `unused_keys_to=`, `editable=`, `line_numbers=`, `scroll_past_end=`, `selection_color=`, `highlight_color=`, `caret_line_color=`
- **Parts of a text**, in a `text_theme`: `bullet=`, `header_background=`, `indent=`, and of `h1`, `code_block`, `link`, `quote`, `quote_bar`, `rule`, `list`, `picture`, `table`, `task`
- **Lists, grids, tabs**: `cols=`, `cells=`, `areas=`, `row_height=`, `col_span=`, `row_span=`, `span=`, `full_row=`, `layout=`, `bars=`, `scrollbar_side=`, `level=`, `leaf=`, `type=`, `overflow=`
- **Pages and pictures of your own**: `page=`, `open_pages_inside=`, `draw=`, `depth=`, `capture_mouse=`, `page_transition=`, `page_item=`, `page_shared_as=`
- **A window's title bar**: `action=`, `show_under_system_title_bar_macos_linux=`
- **Which panes a person drags**: `can_drag=`, `can_drag_pane_to_new_window=`
- **Of a style**: `for=`

## Events

- **Press**: `on:activate=`, `on:double_click=`, `on:press=`, `on:release=`, `on:autorepeat=`
- **A new value**: `on:change=`, `on:edit=`, `on:select=`
- **Lists and tabs**: `on:open=`, `on:close=`, `on:reorder=`, `on:drag_out=`, `on:reselect=`, `on:pane_from_outside=`
- **Links and tasks**: `on:run_activate=`, `on:task_toggle=`
- **Keys and the mouse**: `on:key=`, `on:hover=`, `on:wheel=`, `on:zoom=`, `on:pointer=`, `on:pointer_multi=`
- **A box shows and hides**: `on:show=`, `on:hide=`
