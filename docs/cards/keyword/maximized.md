The state of a `WindowButton` while its window is as large as its screen. Written in the button's block: the place for the other sign of the button that maximizes.

```gogo
TitleBar bar width=fill, height=36, show_under_system_title_bar_macos_linux=true {
    Label title text="Notes", width=fill
    WindowButton maximize action=maximize, width=46 {
        Label sign text="□", halign=center, valign=center
        when maximized sign.text="❐"
    }
}
```
