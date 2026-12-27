# person_dungarees friction (P6; builder `kit/_townsfolk.py` and `kit/_townsfolk_parts.py`)

- LOD2 is limited to 15 % of LOD0, so a lean LOD0 failed the coarse LOD. Extra torso columns in LOD0 paid for it. Side buns read as detached lumps; the hair is now one rolled shape.

Shared by the five (`kit/_townsfolk_parts.py`):
- **A hem's motion follows the thigh, so U must reach 1 well above the hem.** With a straight ramp to the hem, a trailing shin came through the back. `hem_motion(z0, z1)` ends the ramp early and the back is flared.
- **A lining must use the outer cloth's columns.** Other counts cut its chords across the outer curve and show at the hem.
- **The neck needs its own foot ring.** A cone guess left a gap of daylight above an open collar; the foot is now marched on the head's surface and reaches below any collar.
- **A LOD2 trouser top that starts at its own row opens a gap at the waist.** `trousers` keeps row 0.
- **Skin between hanging hair and the neck.** The head is one surface, so it bridges from the hair to the neck and that web was painted as skin. `web` lets the hair's paint reach over it.
