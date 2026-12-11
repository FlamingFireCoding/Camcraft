## #4662 (#4357, #4358) - Sodick wire posts: short condition ids pad to the C word; LN2W names Approach Pattern

**Decided.** Both Sodick wire posts (`sodick-wire.cps`, Mark 21;
`sodick-ln2w.cps`, LN2W) pass the operation's condition id through one
helper, `conditionWord`, when the `EdmCondition` parameter arrives. An id
of exactly `C` and one to three digits becomes `C` and three digits
(`C1` -> `C001`, `C02` -> `C002`). Any other id is kept as it is and the
existing C-word check refuses it by name, for the cut and for a skim, as
before (`C`, `C1000`, `c1`, `C01A`, `C-1`, `1`). The machine-file row
lookup (`conditionRow`, the #3214 kerf-gap note) compares the padded forms
on both sides, so a table row named `C1` still gives `C001` its gap. Because
the id is padded before the LN2W offset law runs, `C1` is the `C001` that
`H001` goes with (#4076).

The LN2W header of an offset program (a COMP record in any section) gets
one note: `THE LN2W MANUAL RECOMMENDS CONTROL PARAMETER APPROACH PATTERN =
1 WITH THE WIRE OFFSET - CHECK IT AT THE CONTROL BEFORE START`. A
wire-centre program does not get it.

**Why.** Sodick Inc., "Wire EDM Machine Operation Training, LN1W / LN2W
Control" (part number 6300015, January 2012; public at
fab.cba.mit.edu/content/tools/sodick_edm/sodick_user_manual_small.pdf):
its taper program example writes `N0030 C1` (printed p. 67), and its word
list gives the three-digit word ("C001 for the first cut, C002 for the
second cut", p. 56). The post writes the three-digit word that both posts
already write and that the goldens pin; the short form is accepted as
input only. The same manual's wire offset chapter (Global offset changing,
p. 63) notes "Recommended to use parameter Approach Pattern =1". The post
cannot set a control parameter, so the header names it for the operator,
like the other operator notes.

**Dropped.** Writing the short form (`C1`) as the word: the existing
output and its goldens use three digits, and the issues ask for `C001`.
Case-insensitive ids (`c1`): the check was case-sensitive before and no
manual example uses lower case. Four digits and more: outside C000 to
C999. Writing `FLAG7D` or the Approach Pattern parameter itself: not a
program word in the manual's examples.

**Cost to change later.** Low: one helper and one note in each post; the
pins are `script_edm` `sodick_short_condition::*`.
