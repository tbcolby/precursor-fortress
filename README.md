# precursor-fortress

A small fortress-building management sim for [Precursor](https://precursor.dev), inspired by Dwarf Fortress (it is not DF and borrows nothing from it). Seven dwarves who like, fear and remember things, a starter fortress with a name of its own, eleven levels of rock below it that nobody has seen, twenty goals, a trader, visitors who mean well or not, twelve stories that ask you to decide something, and a book that writes it all down, and lies under your next fortress.

| | | |
|---|---|---|
| ![The first key](docs/first.png) | ![A fortress in its tenth year](docs/hill.png) | ![A cave with water on level 9](docs/cave.png) |
| ![Somebody who lives there](docs/dwarf.png) | ![A warning](docs/warning.png) | ![A spear with a name](docs/spear.png) |
| ![A year in the book](docs/book.png) | ![The hall of the fortress before](docs/hall.png) | ![A story that wants an answer](docs/story.png) |

Pictures from the app's own drawing code, run on a computer.

## How it plays

- The world is 12 levels of 40x30 cells, drawn as 16x16 pictures. The map scrolls by half a window when the cursor gets to its edge. Brick is wall, layered lines are rock (denser the deeper you are), diamonds are ore, black with light on it is water, white is open. The strip at the right is the hill from the side: a box for each level that anybody has seen, a dash for each dwarf on it, a cross where work is waiting, and a thick box around the level you are looking at.
- Level 0 is the hill: hall, three bedrooms, workshop, farm and storage, and a shaft into the rock. Below are clay, limestone, granite, slate and black rock. There is a cave on level 4 that goes on to level 5, a sea on level 8, another cave on level 9 and something old at the bottom.
- What nobody has seen is drawn as rock. You can mark it for digging; you find out what it is when a miner gets there. A cave is seen as a whole by whoever breaks in.
- Mark rock for digging (`m`/Enter), a whole block (`r`, go to the other corner, Enter), or stairs down (`g`), and somebody comes to dig it. Each sets out for the nearest order that nobody else has taken: +2 stone per cell, +3 ore or more from ore veins, bright stones from the rarer veins, and a small chance of ore from plain rock. Deep rock takes up to four times as long; skill makes up for some of it.
- Dig beside a lake and it runs into the tunnel, up to 25 cells of it and down the stairs first, and dries again after some weeks. Nobody drowns, but nobody likes it.
- Four kinds of animals live down there: lantern moths that come to look at people, blind newts, slow mossbacks that eat mushrooms, and hookjaws, which bite whoever comes within a step and then want to be left alone. A bite hurts and never kills. Animals begin to move when their cave has been found.
- Giant mushrooms grow in the caves. Woodcutters fell them for wood and food if they are nearer than the trees; new ones grow in spring.
- **Work runs itself.** Everybody has a job: a kind of work that comes first for them (mining, farming, woodcutting, making, carrying), "anything", or rest. Whoever has nothing of their own to do takes the first thing the fortress needs, in the order on the orders page (`o`): farm if food is short, make what is missing, carry, cut wood if wood is short, dig. The same page says how much of six things there should always be.
- What is dug lies where it fell, the harvest lies in the fields. People carry up to ten at a time to the nearest store or barrel; only what is there counts as in the stores. Without any store it all stays where it is.
- Six recipes: 3 ore make 2 metal (furnace), 5 food make 8 drinks (still), 3 metal and 1 wood make a good pick (anvil), a bright stone and 1 metal make a trinket (bench), 2 cloth make a coat (bench), 2 metal and 1 wood make a spear (anvil). A good pick strikes every second tick instead of every third; whoever takes it knows who made it.
- Twenty goals, one after another, from "Dig into the rock" to the bottom, level 11. The current one is on the map screen, and the help says how to meet it. The best score is kept from one fortress to the next.
- **Farming** dwarves work the farm plots and produce food (not in winter); crops are planted each spring and harvested each autumn (5 food per crop). **Woodcutting** dwarves go up to the surface and fell trees for wood; young trees grow each spring. Dwarves walk a tile a tick and work every third tick. Skills improve slowly with use.
- Needs come first, then the job resumes: dwarves eat when hungry and sleep when tired, and keep the job you gave them.
- Happiness drifts up or down with their life: food, drink, rest, a bed for everyone, and tables and chairs. Only a dwarf below 35 may throw a tantrum.
- Build on bare floor: bed, table, chair, door, barrel, still, bench (wood), wall, furnace (stone), anvil (metal), hearth (stone), strong door and trap (metal), store (free). Every stock and all furniture count toward the score. The build menu can also take down what is under the cursor; nothing is given back.
- **Winter** (30 days of 120): nothing grows, a meal takes 3 food instead of 2, and each hearth burns one wood a day. In autumn and winter the map says what the winter takes and what there is: 9 food for each person and 30 wood for each hearth. People get cold from 0 to 100: slowly indoors, faster in the snow, not at all within 8 steps of a burning hearth or from level 3 down. At 60 (30 outside) they go where it is warm; at 100 they lose health. A coat stops it indoors.
- **The gleaners** come to the gate from year 2 on, two to five of them, every 100 to 200 days (70 to 130 from year 3 on), and ask for food. You give all, half or nothing. What they think of you goes from -100 to 100: +30, +10 or -25. The worse it is, the likelier they come in after a no (45 in 100 at 0, 12 less for each guard). Each carries off up to 12 food. From 40 on they may leave cloth and metal at the gate instead of asking. From 30 on, if they get all they ask for, one stays if there is a spare bed.
- **Slagbacks** come out of an open cave after ore and metal. In year 2 it is one, if there are at least 8 of those in the stores, every 130 to 260 days. Each eats up to 8.
- **From year 3 on** slagbacks come every 65 to 115 days, two at first and up to four later, and are announced 14 days before. When they have eaten, or found nothing, they go for people, until each of them has killed somebody or has had enough. Gleaners who think badly of you (-40 or worse) and are sent away again come back nine days later, up to eight of them, and take what they can carry. Three winters in four are hard, which you are told on the first day of autumn: a meal takes 5 food, a hearth burns 2 logs a day, and it gets cold indoors twice as fast. Each warning opens a page with what helps and how much of it there is; `t` opens it again. If slagbacks find no way up for five days, because of a wall, they give up.
- **What that means**, over 300 games of eight years each by simulated players: somebody who digs and builds but puts nobody on the farm or on guard and ignores every warning lost 173 fortresses, the first in year 4; somebody who only acts when a warning comes lost 28; somebody who keeps guards, spears, traps and enough food all along lost 1, and in 214 of the 300 nobody died at all. `core/tests/players.rs` plays them. A fortress nobody touches digs no caves open and goes on for centuries.
- **Fights**: guards, and friends of whoever is fighting close by, strike once every 3 ticks. Skill (0 to 20) and a spear decide how often and how hard. Practice alone takes the skill to 8, with somebody else to 14, the rest only comes from fights. Below 20 health people run, unless a friend is still fighting beside them.
- **The trader** comes on day 8 of every autumn and stays for 12 days. Things have a worth (wood, food, drinks and ore 2, cloth 5, metal 6, bright stones 10, coats 14, picks 16, trinkets 26); what you give counts for four fifths. What you ask for comes next year.
- When three or more people sit by the fire, about once a week one of them tells a line of the chronicle, word for word, and the others remember it.
- Food on the ground goes bad, one from each heap every day.
- Migrants arrive (about three events in ten, one event every 50 ticks) only if you own more beds than dwarves, up to 12 dwarves, and from year 3 on only if fewer than two have died this year and last. A dwarf with maximum hunger and no food loses health and dies; when the last dwarf dies the fortress falls and you can start a new one.
- Now and then somebody comes to you with something: three knocks from the other side of the rock, a quarrel about a chair, a star in the grass. Time stops until you choose. Backspace puts it off (`t` opens it again); if you never answer, the second choice happens by itself before the next story. Each of the twelve comes once before any comes twice, unless what is left doesn't fit the season, the first on day 4 or 5 and then every 12 to 23 days. Some end differently from one fortress to the next.
- Each dwarf likes two things of eight and may fear one of four. In their own time (after a meal, or when idle) they go where they like to be or to a friend. Fear of the deep makes them take higher work first; fear of water or animals makes them run; each time they face it counts, and in the end it is gone.
- Bonds run from -100 to 100 between two people and grow from meals, evenings, work and danger shared, all of it in the simulation. From 50 they are friends (three close ones at most), below -40 they don't speak: they quarrel when they meet, and only something that counts mends it, such as sitting with the other when hurt. The first seven bring two friendships and one grudge with them.
- A dwarf below 75 health lies down until better. A friend who sits with them makes it go half as fast again.
- Everybody remembers up to seven things, each written down with its season when it happened. They fade as a mood, and the page says what weighs most now.
- **Carvings** are asked for in the build menu, on a wall or on rock beside a floor, 24 at most. Somebody goes there in their own time and carves for four days what weighs most in their memory and is on no wall yet. Now and then somebody with a strong memory does it unasked, on a wall of the hill.
- **Songs**: if somebody by the fire has lost a friend who has a grave, they make a song about them, ten at most. Its lines are made from what is known about the dead: cells dug, trees felled, how deep they went, their closest friend, how they died, for whom they stayed. Singing makes the loss weigh less.
- **Things with a name**: a pick gets one when it opens a cave, a spear when whoever struck the most blows in a fight that was won carries it, eight at most. When their owner dies they lie there like anything else, and the next who takes a pick or a spear from the stores takes that one first. It can be sold.
- Who comes to a fortress, and in which order, is picked from 72 names by its seed. Fortresses from before 0.8 keep the old order.
- Whoever dies gets a grave on the nearest free floor. It can be walked over, not built on.
- **The book** (`l`) keeps the founding, the stories, goals, newcomers and deaths by year and season, 100 lines at most; when it is full, lines written twice go first. Each year opens with its numbers and a picture of the memory that weighed most in it. A dwarf's page says what they have dug and felled and what they are known for, and so does their line in the book when they die.
- **Old fortresses**: when a fortress falls or is abandoned its book goes on the shelf (the last 20). The next one is founded over it. On level 3 is its hall, with its last four carvings and graves, and the named pick or spear that has been through the most hands, if there is one. All of that is copied into the new fortress when it is founded, so the game stays the same for the same seed and the same old book. A fortress that ended in its first year with little to tell leaves nothing; then the one before it is taken.
- The surface follows the seasons: flowers, leaves on the ground, snow. If the cat may stay it walks about on the map, and everybody is a little happier.
- Resources never exceed 99,999; all stats and skills are clamped.
- One tick is a second of real time **while the app is in front**; `f` makes it 4 or 12 ticks a second. A day is 10 ticks, a year 120 days. Reading the help or a warning and talking to somebody at the gate stop the clock, and a first fortress waits for its first key. Nothing runs, and no time is made up, while another app has focus.

## Keys

| Screen | Keys |
|---|---|
| Map | Arrows move the cursor; `,` and `.` (or F2 and F3) one level up or down; `m` or Enter mark/unmark dig (Enter on somebody opens their page); `r` mark a block; `g` stairs down; `b` build; `d` dwarves; `c` go to the next dwarf; `l` book; `a` carvings, songs and things with a name; `t` the story that is waiting, or the danger that is coming; `o` orders; `i` stores; `x` trade; `s` smelt once more; `w` brew once more; Space pause; `f` speed; `n` twice to start over; `?` or F1 help; Backspace or F4 leave |
| Block | Arrows to the other corner, Enter or `r` mark all of it (or call it off if all is marked), Backspace never mind |
| Dwarves | Up/Down pick, `1` to `8` give a job, Enter detail, `c` show on the map, Backspace or F4 back |
| Dwarf detail | Up/Down next dwarf; `1` idle, `2` mining, `3` farming, `4` woodcutting, `5` making, `6` carrying, `7` anything, `8` guarding; Backspace or F4 back |
| Build | Up/Down pick, Enter build at the cursor or take down what is there, Backspace or F4 back |
| Orders | Up/Down pick, Left/Right move a kind of work up or down, or keep less or more; `i` stores; Backspace or F4 back |
| Art | Up/Down the others, `c` go to the wall it is on, Backspace or F4 back |
| Stores | Up/Down pick, Enter ask for one more, `o` orders, Backspace or F4 back |
| Gate | `1` give all, `2` half, `3` nothing, or Up/Down and Enter; Backspace later, `t` opens it again |
| Trade | Up/Down pick, Left give, Right take, Enter shake hands, `n` more of it next year, Backspace or F4 back |
| Story | Up/Down pick, Enter choose, `1` or `2` choose at once, Backspace or F4 later |
| Book | Left/Right turn the page, `l` daily news, `o` old fortresses, Backspace or F4 back |
| Daily news | Up/Down scroll, `l` the book, Backspace or F4 back |
| Old fortresses | Up/Down pick, Enter read, `l` this one's book, Backspace or F4 back |
| Help | Right and Left between keys, what the pictures are and how to last, Enter or Backspace to the map |
| Fortress fallen | Enter new fortress, `l` its story, Backspace or F4 leave |

The menu key (centre of the D-pad) is consumed by Xous and never reaches the app.

## Storage

PDDB dictionary `fortress`, key `fortress`: one versioned JSON text, packed to 6 to 20 KB by `core/src/pack.rs` (map, what has been seen, orders, dwarves, resources, calendar, messages, chronicle, RNG state). It is saved when the app leaves or goes to the background, every 600 ticks (10 minutes at normal speed) of play, and when the fortress falls; only if something changed. Data that can't be read or is from a newer version is never overwritten (the game then runs unsaved), and a basis change doesn't replace a game with unsaved progress. Maps are validated on load, so a damaged save is rejected rather than trusted; damaged parts of the story are left out and the fortress still opens. Key `legends` holds the names of the fortresses of old, and `book1`, `book2` and so on their books (about 5 KB each), written when one ends. Every fortress saved since the first version opens: 0.2's hill is kept to the last cell, and what is under it is made from the fortress's name, so it is the same each time. Fortresses from before 0.2 also get a name and start their chronicle from that day.

## Limitations

- Building is done the moment you ask for it, from what is in the stores. Water is a flood that spreads and dries, not a simulation of water.
- It has run in an emulator that runs the real Xous, never on a device. `capture.py` for Renode is written but has not been run.
- The map goes to another level or half a window on at most four times a second, so that holding the key never makes the screen flicker.

## Building

Builds inside a [xous-core](https://github.com/betrusted-io/xous-core) tree. With [xous-dev-toolkit](https://github.com/tbcolby/xous-dev-toolkit):

```bash
bin/integrate --xous-root ~/xous-core --grade ~/Dev/precursor/precursor-fortress
```

Host tests alone: `cd core && cargo test`.

## Layout

```
core/src/tile.rs      tiles, their signs in the save, what can be walked, dug and built on
core/src/world.rs     the hill, dwarves, economy, calendar, orders, save format
core/src/deep.rs      what is under the hill, made from one number
core/src/life.rs      animals and water
core/src/path.rs      finding a way
core/src/trouble.rs   gleaners, slagbacks, doors, traps, guards
core/src/menace.rs    what threatens from year 3 on, and the warnings
core/src/say.rs       every text that counts something, for one and for many
core/src/winter.rs    cold, fire, the trader, evenings
core/src/work.rs      goods, carrying, workshops, what comes first
core/src/mind.rs      likes, fears, bonds, memories, free time, graves
core/src/lore.rs      carvings, songs, picks and spears with a name
core/src/scene.rs     the big pictures of them
core/src/history.rs   the book, the shelf's books, the old hall
core/src/pack.rs      saves made small
core/src/tale.rs      the twelve stories, their pictures and what comes of them
core/src/canvas.rs    a one-bit picture in memory
core/src/art.rs       every picture on the map
core/src/draw.rs      the map, the gauge and the cursor
core/tests/           random games, old saves, rules
core/examples/        pictures of the map, a fortress that plays itself, hundreds of them for many years
src/main.rs, app.rs   GAM registration, key mapping, screens, saving
src/app/plan.rs       the pages about work and stores
src/app/trade.rs      the page with the trader
src/app/gate.rs       the page with whoever is at the gate
src/app/lesson.rs     the first minutes, and the page with a warning
src/app/book.rs       the book and the shelf
src/app/gallery.rs    the page with a carving, a song or a thing with a name
```

## Author

Tyler Colby, [Colby's Data Movers, LLC](https://colbysdatamovers.com). Licensed under the Apache License, Version 2.0 (see [LICENSE](LICENSE)).
