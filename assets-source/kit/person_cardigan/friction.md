# person_cardigan friction (P6; builder `kit/_townsfolk.py` and `kit/_townsfolk_parts.py`)

- Hair strands painted by angle alone ring the crown like wood grain. Strands now fall along the hair's direction. The palettes hold no yellow, so ref-1's cardigan colour cannot be matched.

Shared by the five (`kit/_townsfolk_parts.py`):
- **A hem's motion follows the thigh, so U must reach 1 well above the hem.** With a straight ramp to the hem, a trailing shin came through the back. `hem_motion(z0, z1)` ends the ramp early and the back is flared.
- **A lining must use the outer cloth's columns.** Other counts cut its chords across the outer curve and show at the hem.
- **The neck needs its own foot ring.** A cone guess left a gap of daylight above an open collar; the foot is now marched on the head's surface and reaches below any collar.
- **A LOD2 trouser top that starts at its own row opens a gap at the waist.** `trousers` keeps row 0.
- **A dark forearm on LOD1 and LOD2.** The last sleeve row (t 0.965) sits on the cuff's turn, where the normal points down, and with no row above it that shades the whole forearm. A row at t 0.94 fixes it. `person_cap` has the same fault and was left as approved.
- **Skin between hanging hair and the neck.** The head is one surface, so it bridges from the hair to the neck and that web was painted as skin. `web` lets the hair's paint reach over it.
