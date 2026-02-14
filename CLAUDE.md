# Build Notes — Dwarf Fortress ASCII

## What This Is
Dwarf Fortress-inspired ASCII fortress sim for Precursor. The 32nd and final app in the ecosystem.

## Architecture Decisions
- **42x28 grid**: Fits monospace glyphs at ~8px wide on 336px screen
- **16 tile types**: Classic DF glyph mapping (#=wall, .=floor, @=dwarf, etc.)
- **Pre-generated map**: Deterministic fortress layout rather than procedural generation (simpler, reproducible)
- **Dwarf AI**: Simple state-based (job + needs) rather than full goal-based planning
- **2-second tick**: Balances playability with Precursor's rendering speed
- **7 screens**: Most complex state machine in the ecosystem (Help, Map, DwarfList, DwarfDetail, JobAssign, BuildMenu, Messages)

## Key Implementation Details
- Calendar: 30-day seasons, 4 seasons per year, seasonal crop/harvest events
- Resources: 6 types with production chains (ore→metal via smelting, food→drinks via brewing)
- Building costs: Wood for furniture, stone for walls, metal for anvils
- Fortress score: Composite of rooms, furniture, wealth, and dwarf happiness
- Random events every 50 ticks using LCG PRNG
- Dwarf needs: Hunger increases, energy decreases; auto-eat at 80+, auto-sleep at <20

## GAM API Pattern
Standard simplified GAM API. Map rendered as monospace text lines via post_textview with GlyphStyle::Small.
