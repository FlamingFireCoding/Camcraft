## #9658 - A rapid through the peak that a round end left is held, by one check that only adds

**Decided.**
1. The rapid law of `main` stays as it is, each read of it. `verify::peak` is one more read behind it. `rapids` asks it only about a rapid that all other reads pass, and it can only hold. So no rapid that `main` holds can pass: this follows from the form of the code and not from a list of cases.
2. It names a rapid only where metal is certain. Each word of the situation of #9658 is one check, and what is not known is a "no": a ball or a bull nose with its corner inside its flutes (no point, outline, undercut or pilot), an upright cut and an upright rapid, the outline of a flat-topped stock or the true round of a lying bar, an earlier cut that reached the point, and metal from one gouge tolerance up.
3. A cut is read at the lowest place where its end came over the point, and a chord of an arc as near and as low as the true arc can be. So the metal that is named did stay. One thing is held without that proof: a rapid whose search needs more squares than `rapids_capsule` permits. None of the jobs below is a clear rapid that is held for this.
4. The scoped salt `round-end-peak-9658` marks the saved path of a ball or a bull nose under the stock top as stale once. Each other tool keeps its stamp.

**Why.** The form before this one lowered the cuts inside the reads of `main`. It repaired #9658, and it also let go of rapids that `main` held: each round of review found a new kind (an open mesh, a coarse part, a roof, a form mill, a bearing, a tip taller than its flutes). The coordinator decided for one rule: https://github.com/NeoTech/Camcraft/pull/9739#issuecomment-8280779000. That decision permits a proof that frees a rapid in the situation of #9658. This form needs no such proof, because #9658 asks for a hold and not for a rapid that is free.

**Measured** against `main` `a384a3a6df`, the same jobs on both:
- 24,000 chance jobs of 12 tools, 5 stocks and 7 parts, with flat, sloped, round, plunge and leaning cuts: `main` holds 14,840. Of those the new law passes 0. It holds 85 more, each with a ball or a bull nose.
- 5,400 jobs of a ball and a bull nose against a height field of our own: 3,548 go at least 0.05 mm through metal. `main` passes 185 of them, the new law 4, and in each of the 4 the metal is stock that no cut reached. No clear rapid is newly held.
- 6,300 jobs with edges, slopes, bars and rounds: 0 holds lost, 97 new. The judge called 4 of them clear on its coarse grid. The two with the most air were asked again on a grid of 0.01 mm, and both are in metal, 0.084 and 0.021 mm deep.

- Time, a ball finish of 12,504 moves with 60 links of up to 100 mm straight over its cusps, debug build, busy host: 4.6 s against 0.9 s. The same finish without those links: 0.14 s against 0.10 s.

**Dropped.**
- The lift of each cut inside `Rest`, `rapids_capsule`, `sliced_stock_capsule` and the posed reads, and the true height of the stock and of the part beside it.
- One more condition on `sure` for the tip that is taller than its flutes. It closes that class and not the next one.

**What this does not reach.** In each of these the answer is that of `main`:
- Metal that `main` misses beside a drill, a taper, a form mill or a counterbore, beside a cut of a leaning tool, on a leaning rapid, in a stock with a sloped or an open top, and in stock that no cut reached and that lies between two samples of a rapid.
- A peak narrower than about 0.01 mm in the search.
- Clear rapids that `main` holds: over a slope that a cut took lower at one end, beside a part in a finish pass, over the cut round of a lying bar.
- The depth in the advice for a plunge, and the reads of the neck, the shank and the hidden stock.

**Cost of a change.** Small: one module, one call in each of the two branches of `rapids`, one salt. To free a clear rapid later needs its own proof and its own issue.
