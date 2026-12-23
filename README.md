# precursor-fortress

A small fortress-building management sim for [Precursor](https://precursor.dev), inspired by Dwarf Fortress (it is not DF and borrows nothing from it). Seven dwarves, a hand-built starter fortress with a name of its own, a map of small pictures, ten goals, twelve stories that ask you to decide something, and a chronicle that writes it all down.

## How it plays

- The map is 40x30 tiles and fits the screen whole. Black is wall, stripes are rock, diamonds are ore, white is open floor; a box is your cursor and a cross is a dig order. Rooms (hall, three bedrooms, workshop, farm, storage) are joined by doors and corridors; a shaft runs down into the rock. On a smaller screen the map scrolls to follow the cursor.
- Ten goals, one after another, from "Give a dwarf the mining job" to a score of 6,000. The current one is on the map screen, and the help says how to meet it. The best score is kept from one fortress to the next.
- Mark rock or ore for digging (`m`/Enter), then give dwarves the **Mining** job. Miners walk to the nearest reachable order and dig it: +2 stone per tile, +3 ore from ore veins, and a small chance of ore from plain rock. With no orders there is no stone.
- **Farming** dwarves work the farm plots and produce food (not in winter); crops are planted each spring and harvested each autumn (+5 food per crop). **Woodcutting** dwarves go up to the surface and fell trees for wood; young trees grow each spring. Dwarves walk a tile a tick and work every third tick. Skills improve slowly with use.
- Needs come first, then the job resumes: dwarves eat when hungry and sleep when tired, and keep the job you gave them.
- Happiness drifts up or down with their life: food, drink, rest, a bed for everyone, and tables and chairs. Only a dwarf below 35 may throw a tantrum.
- Build on bare floor: bed, table, chair, door, barrel (wood), wall (stone), anvil (metal). Smelt 3 ore into 2 metal (`s`), brew 5 food into 8 drinks (`w`). Every stock and all furniture count toward the score. The build menu can also take down what is under the cursor; nothing is given back.
- Migrants arrive (about three events in ten, one event every 50 ticks) only if you own more beds than dwarves, up to 12 dwarves. A dwarf with maximum hunger and no food loses health and dies; when the last dwarf dies the fortress falls and you can start a new one.
- Now and then somebody comes to you with something: three knocks from the other side of the rock, a quarrel about a chair, a star in the grass. Time stops until you choose. Backspace puts it off (`t` opens it again); if you never answer, the second choice happens by itself before the next story. Each of the twelve comes once before any comes twice, the first on day 4 or 5 and then every 12 to 23 days. Some end differently from one fortress to the next.
- The chronicle (`l`) keeps the founding, the stories, goals, newcomers and deaths by year and season, 60 lines at most. A dwarf's page says what they have dug and felled and what they are known for, and so does their line in the chronicle when they die. A fortress that falls or is abandoned joins the legends under the chronicle (the last 20).
- The surface follows the seasons: flowers, leaves on the ground, snow. If the cat may stay it walks about on the map, and everybody is a little happier.
- Resources never exceed 99,999; all stats and skills are clamped.
- One tick is 2 seconds of real time **while the app is in front**; `f` runs 4 or 12 ticks in that time. Reading the help stops the clock. Nothing runs, and no time is made up, while another app has focus.

## Keys

| Screen | Keys |
|---|---|
| Map | Arrows move the cursor; `m` or Enter mark/unmark dig; `b` build; `d` dwarves; `l` chronicle; `t` the story that is waiting; `s` smelt; `w` brew; Space pause; `f` speed; `n` twice to start over; `?` or F1 help; Backspace or F4 leave |
| Dwarves | Up/Down pick, `1` to `4` give a job, Enter detail, Backspace or F4 back |
| Dwarf detail | Up/Down next dwarf; `1` idle, `2` mining, `3` farming, `4` woodcutting; Backspace or F4 back |
| Build | Up/Down pick, Enter build at the cursor or take down what is there, Backspace or F4 back |
| Story | Up/Down pick, Enter choose, `1` or `2` choose at once, Backspace or F4 later |
| Chronicle, daily news | Up/Down scroll, `l` switches between the two, Backspace or F4 back |
| Fortress fallen | Enter new fortress, `l` its story, Backspace or F4 leave |

The menu key (centre of the D-pad) is consumed by Xous and never reaches the app.

## Storage

PDDB dictionary `fortress`, key `fortress`: one versioned JSON blob (under 24 KB, tested: map glyphs, dig orders, dwarves, resources, calendar, messages, chronicle, RNG state). It is saved when the app leaves or goes to the background, every 600 ticks (20 minutes) of play, and when the fortress falls; only if something changed. Data that can't be read or is from a newer version is never overwritten (the game then runs unsaved), and a basis change doesn't replace a game with unsaved progress. Maps are validated on load, so a damaged save is rejected rather than trusted; damaged parts of the story are left out and the fortress still opens. Key `legends` holds the fortresses of old, written when one ends. Fortresses from before 0.2 open as they were, get a name and start their chronicle from that day; their dwarves go by new names.

## Limitations

- Dwarves don't haul, build or fight; jobs are Idle, Mining, Farming and Woodcutting. There is no z-level, water flow, or combat.
- Layout hasn't been checked on a device. Renode capture not yet run: `capture.py` is written but not executed; verification so far is the hosted build, clippy, lint and host tests.

## Building

Builds inside a [xous-core](https://github.com/betrusted-io/xous-core) tree. With [xous-dev-toolkit](https://github.com/tbcolby/xous-dev-toolkit):

```bash
bin/integrate --xous-root ~/xous-core --grade ~/Dev/precursor/precursor-fortress
```

Host tests alone: `cd core && cargo test`.

## Layout

```
core/src/tile.rs      tiles, glyphs, walkability
core/src/draw.rs      the map as rectangles
core/src/tale.rs      the twelve stories, their pictures and what comes of them
core/src/world.rs     map generation, dwarf AI, economy, calendar, save format
core/tests/sim.rs     connectivity, long-run bounds, economy, save/restore tests
src/main.rs, app.rs   GAM registration, key mapping, drawing, saving
capture.py            Renode capture sequence (not yet run)
```

## Author

Tyler Colby, [Colby's Data Movers, LLC](https://colbysdatamovers.com). Licensed under the Apache License, Version 2.0 (see [LICENSE](LICENSE)).
