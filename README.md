# Dwarf Fortress ASCII

A Dwarf Fortress-inspired ASCII fortress builder and management sim for the Precursor handheld.

## Features

- **ASCII Map**: 42x28 tile grid with 16 tile types rendered as classic DF glyphs
- **7 Dwarves**: Each with name, job, happiness, hunger, energy, and skills
- **Resource Management**: Stone, wood, food, ore, metal, and drinks
- **Mining**: Designate rock/ore tiles for excavation
- **Building**: Construct furniture (bed, table, chair, door, wall, barrel) from resources
- **Farming**: Seasonal crop planting and harvesting
- **Job Assignment**: Assign dwarves to mining, farming, building, hauling, or idle
- **Smelting & Brewing**: Convert ore to metal, food to drinks
- **Calendar**: Year/season/day system with seasonal events
- **Random Events**: Caravans, tantrums, ore discoveries, migrants
- **Fortress Score**: Composite score from rooms, furniture, wealth, and happiness
- **Message Log**: Scrollable history of fortress events

## Screens

1. **Help** — Controls reference and tile legend (shown on launch)
2. **Map** — Main fortress view with cursor, dwarves, and resource bar
3. **Dwarf List** — Browse all dwarves with stats overview
4. **Dwarf Detail** — Full stats and skills for selected dwarf
5. **Job Assign** — Change a dwarf's current job
6. **Build Menu** — Select and place furniture at cursor
7. **Messages** — Scrollable fortress event log

## Controls

### Map View
- **Arrows**: Move cursor
- **D**: Dwarf list
- **B**: Build menu
- **M**: Mine at cursor
- **L**: Message log
- **S**: Smelt ore to metal
- **W**: Brew food to drinks
- **Space**: Pause/resume simulation
- **?**: Help screen
- **Menu**: Quit

### Dwarf Views
- **Up/Down**: Browse dwarves
- **Enter**: View detail
- **J**: Assign job
- **1-5**: Select job type

## Tile Legend

| Glyph | Tile | Glyph | Tile |
|-------|------|-------|------|
| `@` | Dwarf | `#` | Wall |
| `.` | Floor | `+` | Door |
| `B` | Bed | `T` | Table |
| `h` | Chair | `A` | Anvil |
| `o` | Barrel | `~` | Farm |
| `"` | Crop | `Y` | Tree |
| `^` | Rock | `*` | Ore |
| `=` | Water | `<` | Stairs |
| `X` | Cursor | | |

## Architecture

```
src/
├── main.rs    — Xous event loop with 2-second tick timer
├── world.rs   — Map generation, dwarf AI, resources, events, calendar
├── app.rs     — State machine (7 states) and input handling
└── ui.rs      — Rendering: map, dwarf list/detail, build menu, log
```

## Development

Built for the [Precursor](https://github.com/nicholasgasior/xous-dev-toolkit) hardware platform running Xous OS.

## Author

Tyler Colby

## License

Apache License 2.0
