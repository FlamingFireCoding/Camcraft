# The solid machine in the 3D pane of camcraft-sim (#9061)

The window drew the machine as its edges, over the picture of the stock. The
edges did not hide each other, so a real model was a tangle of lines.

## What is drawn

- The faces of the posed bodies, each with one light. The nearest face at a
  pixel hides the others.
- The shank and the holder of the tool, where its whole length is stated
  (#9060). They fill the room between the flute and the spindle nose.
- Three colours: the spindle side, the work side, and the tool. None means
  good or bad.

## The stock stays visible

The depth of a face is compared with the depth of the stock at the same pixel.
A face behind the stock is not drawn. A face before the stock is drawn as a
veil, one quarter of the light, so that the cut is seen through a column, a
door or the spindle.

Dropped: solid faces before the stock. The holder and the head then hide the
cut in most views, and the cut is what the pane is for.

## Where it is drawn

The tracer thread draws the faces after the ray march, in the same bands of
rows, on the processor. The march gives the distance along the ray, so the
face is measured along the same ray. The march and its result do not change:
the shade of the stock is the same with and without the machine.

Dropped: a GPU pass. The pane has none, and it would be a second picture that
must agree with the first.

## Limits

- At most 100 000 faces. A larger model is named, not drawn.
- "Fit view" fits the stock and "Fit machine" fits the machine and the stock.
- The picture is not a check. The `machine model` check judges the machine.

## In the layout of #9456

The window that this was written for had one row of controls. In the layout
of `9456-simview-look.md`:

- "Fit machine" is in the View group of the ribbon, beside "Fit view". It is
  off where the picture has no machine. A ribbon under 820 points wide has no
  room for it, and does not show it.
- The status bar says whether the picture has the machine: solid faces, off by
  the switch, or not drawn at this place of the playhead (a part that A has
  turned).
- The veil stays the rule for the view: the cut is seen through the machine.
- The path of the tool and the tool are lines over the picture, so the
  machine does not hide them.

## The machine stands still

The first version undid the travel of the table, so the part stood still and
the machine went past it. On a real machine the column stands and the table
carries the part. The view now shows that.

- The eye stands in the machine. The faces, the stock, the tool and the path
  stay in the stock's frame, and the eye is moved against the travel of the
  table (`Playback::travel_at`). So they cannot come apart.
- "Fit view" holds the part at each place where the table carries it while the
  program feeds.
- "Hold part" in the ribbon gives the first view back: the part stands still.
  The view does not jump at the switch. A ribbon under 890 points wide has no
  room for the button.
- With no machine in the picture the part stands still.

## The pixels of the picture

The first version drew 640 x 480 pixels at the most, and a quarter of them
while something moved, and stretched them over the view: the picture was not
sharp.

- A picture at rest has each pixel of the screen, up to 4 million. Where there
  is room under that limit it has two each way, so that an edge is smooth.
- A picture for an eye or a playhead that moves has the pixels that the
  computer can draw in about 60 ms. The last pictures say how many.
- A new request stops the trace of a picture at rest, so that a drag does not
  wait for it.
- The march keeps the corners and the bricks that it read last, and the
  columns of the shell for all of the playback (`preview::memo`). The values
  are those of the field, so the picture is the same bit for bit.

## A machine or a place that is not stated

A program that comes from CamCraft states no place of the part on the machine,
because the project does not hold one. The picture then had no machine. It had
no playback either where the program goes home, as each posted program does:
the place of home over the part was not known.

- With no `--wcs`, the picture puts the bottom of the stock on the middle of
  the table. Home is then known in the picture, and the program plays.
- A machine with no 3D model of its own (no `urdf` block), or no machine at
  all, gives way to the shipped `generic-vmc.mch`. The window says that it is
  not the machine of the user, and why. Where that file is missing too, the
  boxes that are made from the travel are drawn.
- With `--machine` and `--wcs` stated, the picture has the machine that the
  machine model check judges, also when that is boxes.
- No check reads the assumed place or the generic machine. What needs the
  place stays NOT JUDGED, and so does the result.
- A program for an A axis states its Y0 Z0 on the centerline of that axis. So
  the picture puts the stock on that line of the model, against the platter,
  and the platter turns with the part. The machine is that of the user where
  its 3D model has an A axis, else the shipped `generic-vmc-4axis.mch`. How far
  the part stands out of the platter is not known: it touches it.

## The machine that CamCraft passes

The Simulate button passes the machine file of the setup. The project holds
the machine and not its file, so the file goes along only while it still
states the same machine. Else the simulator opens without it, and the status
line of CamCraft says why.
