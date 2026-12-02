## #3919 - Holder library: CAT30 holders (fifth slice)

**What was decided.**

1. **CAT30** (ASME B5.50 size 30, V-flange) joins the built-in holder
   library as a new taper, in `crates/tools/src/holder_library_cat30.rs`:
   gauge Ø31.75 (1.250 in), flange Ø46.0248 (1.812 in), 3.175 (0.125 in)
   from the gauge line to the flange's back face, a 15.875 (0.625 in)
   thick flange, so the flange front is 19.05 (0.750 in) from the gauge
   line.
2. **The entries** are the ER16, ER20, ER25 and ER32 collet chucks and
   the Weldon side-lock bores 1/4, 3/8 and 1/2 in and 6, 8, 10, 12 and 16
   mm: the same set as BT30, which has the same gauge Ø and a Ø46 flange.
   The inch bores come first (as on CAT40 and CAT50).
3. **The default gauge length** of each entry is 60 mm, the library's
   30-taper default (BT30, SK30). The user sets the real gauge length.
4. **CAT30 is a spindle mount.** `SPINDLE_MOUNTS` (camcraft-post) lists
   it after CAT50, in the library's taper order. A machine file can now
   state `"spindle_mount": "CAT30"` and a CAT30 default holder.
5. **The picker** shows one more grouped row, "CAT30 Weldon", after
   "CAT50 Weldon". The user holder form offers CAT30 as a taper
   (`ConnectionCode` already parses "CAT30").

The outline is drawn by the existing laws of `holder_library.rs`: the
full flange cylinder, the 45-degree flare from the body to the flange
front, the 7/24 cone's radius over the standoff, the profile stops at the
gauge line. The nut and Weldon bodies are the library's shared ER and
Weldon tables.

### CAT30 shank (inch, as published; mm in the code)

| Column | Meaning | CAT30 | CAT40 (check) | CAT50 (check) |
|---|---|---|---|---|
| d1 | gauge Ø | 1.250 | 1.750 | 2.750 |
| d6 | flange Ø | 1.812 | 2.500 | 3.875 |
| a | gauge line to flange back face | .125 | .125 | .125 |
| f3 | gauge line to flange front face | .750 | .750 | .750 |

The CAT40 and CAT50 columns of the same table give the values that the
library already has for CAT40 (slice of #793) and CAT50 (slice 2). This
confirms the column meanings. Column d5 (2.176 for CAT30) is the
measurement over the gauge balls (column d, .2756) in the V-groove, not
the flange Ø; it is not used.

Source (a tooling maker's published catalogue page; the standard itself
was not read):
- ISCAR, "CAT Toolholder Standard, CAT A.N.S.I. B5.50", the INCH table
  (Shank, b, d, d1, G UNC-2B, d3, C, d5, d6, d8, f1, f2, f3, L1, L4, L6,
  L7, e1, d12, a), rows CAT 30, CAT 40 and CAT 50.
  https://www.iscar.com/eCatalog/Ecat/datafileENM/INFO/CAT.pdf
- Gauge length: no CAT30 ER chuck length was read. 60 mm is the BT30
  value of the library; makers list 60 mm / 2.36 in for a 30-taper ER32
  chuck (for example Parlec B30-32ERF236, Haas Tooling BT30 ER32 60 mm).

**Why.** Slice 2 left CAT30 out because no CAT30 table was found
(3919-standard-holders-2.md, gathered into RECOMMENDED.md at the 0.28.0
cut). The ISCAR table gives each CAT30 number that the `Taper` record
needs, and its CAT40 and CAT50 rows agree with the library. Without
these entries a user with a CAT30 spindle had to draw each holder by
hand, and the collision checks judged a hand-made shape.

**Considered and dropped:**
- **CAT30 shrink-fit chucks.** No CAT30 shrink-fit table was read (the
  makers' shops list BT30, CAT40 and CAT50, not CAT30). Left out.
- **CAT30 ER40 / ER50 and Weldon 5/8, 3/4 in and 20 mm.** The Ø63 and
  Ø78 nuts and the Ø44.45 to Ø52 bodies are wider than the Ø46 flange;
  BT30 leaves them out for the same reason.
- **The extended-flange forms (C40F, C50F).** Their flange is thicker
  (Parlec table); no CAT30 extended-flange row was read.
- **NMTB, TG, Morse, R8, ISO 20/25, hydraulic and milling chucks, SF32.**
  Not in this slice; the reasons of the earlier slices stay.

**Cost to change later.** Low. The taper is one `Taper` const; the
entries are one `family()` call. A tool that references a library holder
by name reads the new numbers on the next load.
