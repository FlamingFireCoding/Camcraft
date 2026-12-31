# Simulator preview: three sample programs and the Simulate button

Three programs to try in the window of the simulator (`camcraft-sim-window`).
They are our own, written for this preview. They are samples: do not run them on
a machine.

Run each command in PowerShell, from the root of the repository. The first run
builds the program, which takes some minutes. Keep the quotes: without them
PowerShell splits a value at its commas.

In the window, "Play" runs the program and the slider moves through it. Drag the
picture to turn it, and turn the wheel to zoom. The machine stands still and the
table carries the part; "Hold part" in the ribbon holds the part still instead. The picture shows material and
the machine. It is not the check: the findings are. The vise and the chuck are
judged as fixture boxes and are not drawn.

## 1. A bracket on three axes

`bracket-3axis.nc`: a face mill, a stepped outside profile with rounded corners,
a round pocket, a slot and four peck-drilled holes, in a block of
100 x 70 x 25 mm held in a vise, on the generic 3-axis VMC. The check says
`result: ok`.

```powershell
cargo run --release -p camcraft-simview --features window --bin camcraft-sim-window -- examples/simulator-preview/bracket-3axis.nc --post assets/posts/fanuc.cps --machine assets/machines/generic-vmc.mch --stock '-50,-35,-24,50,35,1' --tools 'T1=40:flat:flute=12:shank=22x30:holder=50x50:no-center-cut,T2=12:flat:flute=28:shank=12x12:holder=40x60:center-cut,T3=8:flat:flute=22:shank=8x12:holder=32x60:center-cut,T4=6.8:point=118:flute=40:shank=6.8x8:holder=32x60' --wcs 'G54=165,-104,-395' --start '0,0,100' --fixture '-50,-47,-45,50,-35,-17' --fixture '-50,35,-45,50,47,-17' --fixture '-50,-47,-70,50,47,-45'
```

## 2. The same bracket with one mistake

`bracket-3axis-crash.nc`: the rapid to the start of the slot says `Z-3.` where it
must say `Z3.` (line 86). The tool then runs through the part at rapid speed,
and the check says `FAIL` at that line. The picture does not take material away
on a rapid, so look at the finding and at the dashed line of the path, which
goes into the part.

```powershell
cargo run --release -p camcraft-simview --features window --bin camcraft-sim-window -- examples/simulator-preview/bracket-3axis-crash.nc --post assets/posts/fanuc.cps --machine assets/machines/generic-vmc.mch --stock '-50,-35,-24,50,35,1' --tools 'T1=40:flat:flute=12:shank=22x30:holder=50x50:no-center-cut,T2=12:flat:flute=28:shank=12x12:holder=40x60:center-cut,T3=8:flat:flute=22:shank=8x12:holder=32x60:center-cut,T4=6.8:point=118:flute=40:shank=6.8x8:holder=32x60' --wcs 'G54=165,-104,-395' --start '0,0,100' --fixture '-50,-47,-45,50,-35,-17' --fixture '-50,35,-45,50,47,-17' --fixture '-50,-47,-70,50,47,-45'
```

## 3. A shaft on a fourth axis

`shaft-4axis.nc`: a square bar of 28 mm, 75 mm long, on the generic 4-axis VMC.
A turns while the tool cuts: the middle of the bar is turned round, six flats are
milled at the end at indexed A angles, and two helical grooves are cut with a
ball end mill, one and a quarter turns each. It takes about a minute to check.

```powershell
cargo run --release -p camcraft-simview --features window --bin camcraft-sim-window -- examples/simulator-preview/shaft-4axis.nc --post assets/posts/fanuc.cps --machine assets/machines/generic-vmc-4axis.mch --stock '-15,-14,-14,60,14,14' --tools 'T1=16:flat:flute=25:shank=16x20:holder=40x60:center-cut,T2=6:ball:flute=20:shank=6x20:holder=32x60:center-cut' --wcs 'G54=-190,-104,-310' --start '0,0,60' --fixture '-15,-18,-18,-3,18,18' --continuous-a '+X' --cell 0.5
```

No check fails, but the result is `NOT JUDGED`, not `ok`: the simulator does not
yet judge all of a program that turns A. These are its words:

```text
NOT JUDGED  continuous A: lines 14-70: 13 lines with a turn of A: the feeds, the travel of A, the fixtures and the machine model are not judged there
NOT JUDGED  continuous A: lines 17-73: 33 lines with A held at an angle other than 0: the fixtures and the machine model are not judged there (which fixtures turn with the A axis is not known)
NOT JUDGED  entry: lines 22-69: a plunge at an indexed A or with a turn of A, or after a cut at one, is not judged
```

The rotary of the machine turns with the part in the picture. No check reads that.

## 4. From CamCraft, with the Simulate button

Build the simulator window first, then start CamCraft. The button looks for
`camcraft-sim-window` in the folder that CamCraft runs from, so both must be
release builds.

```powershell
cargo build --release -p camcraft-simview --features window --bin camcraft-sim-window
cargo run --release -p camcraft-ui
```

Open a project, for example `examples/guide-3d.camproj`, generate it and press
"Post". "Simulate" is then in the header of the G-code window. It opens the
posted program in the simulator, with the stock, the tools and the fixtures of
the project, and with the machine of its setup. The "Simulate" button in the
ribbon is the older playback in the view of CamCraft.

CamCraft does not know where the part stands on the machine. The picture puts it
on the middle of the table. A project with no machine, or with a machine that has
no 3D model of its own, shows a generic mill. The line at the bottom of the
window says so.

A project for a fourth axis opens in the same way, for example
`examples/first-4axis-part.camproj` (A indexes) or
`examples/first-continuous-4axis-part.camproj` (A turns while the tool cuts). The
picture puts the part against the rotary of the generic 4-axis mill. The A axis must
turn the part about X, and Y0 Z0 of the work offset must be on its centerline. For
another setup the button gives the reason in CamCraft.

The result is `NOT JUDGED` for projects that come in this way. The checks of the
stock, the holder and the fixtures run, and so do the travel and the feed limits
of the machine. The first move, the moves to home and a contact with the machine
need the start position and the place of the part. State them under "Offsets" to
have them judged.
