# person_overcoat friction (P6; builder `kit/_townsfolk.py` and `kit/_townsfolk_parts.py`)

- A collar a little inside the neck's radius showed only its points. The hat was first too high and left a bare forehead; its height was refitted to ref-1.

Shared by the five (`kit/_townsfolk_parts.py`):
- **A hem's motion follows the thigh, so U must reach 1 well above the hem.** With a straight ramp to the hem, a trailing shin came through the back. `hem_motion(z0, z1)` ends the ramp early and the back is flared.
- **A lining must use the outer cloth's columns.** Other counts cut its chords across the outer curve and show at the hem.
- **The neck needs its own foot ring.** A cone guess left a gap of daylight above an open collar; the foot is now marched on the head's surface and reaches below any collar.
- **A LOD2 trouser top that starts at its own row opens a gap at the waist.** `trousers` keeps row 0.
- **A dark forearm on LOD1 and LOD2.** The last sleeve row (t 0.965) sits on the cuff's turn, where the normal points down, and with no row above it that shades the whole forearm. A row at t 0.94 fixes it. `person_cap` has the same fault and was left as approved.
- **Check the hems on every LOD.** LOD0 and LOD1 were clean while a leg came 2 to 3 cm through the front of LOD2, whose single front column stretched to a point over the raised thigh. Two columns at the thighs, or for the apron an extra row above the hem, fix it.
