The box an ad banner sits on. The program's ad service says how big the
banner is, and draws it over the box; what the file writes inside shows
while no ad is loaded.

```gogo
View home {
    Column width=fill, valign=top {
        AdBanner adRow width=fill {
            Row plate width=fill, height=fill, background=#3A3320 {
                Label text="Free version, with ads.", width=fill, padding=8
                Button buyAdFree text="Buy ad-free"
            }
            when ad_loaded plate.visibility = gone
        }
        Label title text="Notes", font_size=24
    }
}
```

- **Width** is yours: `width=fill` or a number asks for a banner that
  wide. With no width the box is the standard banner (320 dp wide on a
  phone).
- **Height** is the ad's: the ad service says how tall a banner is for
  the box's width, before any ad loads. Writing a height is an error
  (G7022). The box is never taller than its banner: in a seat or a Row
  that would stretch it, it stays at the top with the banner's height.
- **No ads, no room.** While the program shows no ads (the user bought
  the ad-free version, the platform has no ad service, the program was
  built without ads) the box takes no room and draws nothing. Here the
  title then sits at the top.
- **`when ad_loaded`** in the box's block applies while an ad is loaded.
  The banner is drawn over the box, so hide what you show meanwhile.
- **`visibility=space_only`** on the box keeps its room and shows
  neither banner nor content: for a page that waits before its first
  ad.
- The banner does not slide or fade with a page. It is hidden while a
  page is on its way in or out, and while another page is open above
  this one.

In a page shown here, with no program behind it, the box takes no room.
