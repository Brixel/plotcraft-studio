# PlotCraft Studio — mechanics sheet

Values taken from the reference install — the program this sheet was measured against, called "the
reference" throughout. Static reading only; the reference was never run.
Every value lists its source. Confidence: **observed** = read straight out of a file or the program's
bytes, **derived** = worked out from what was observed, **estimated** = best guess, marked as such.

## 1. What the reference is

- Reference executable: Windows, 32-bit x86, Delphi/C++Builder style binary, symbols stripped.
  Evidence `ev_541ed72168200e8f96c4754eddd9f8517eaaa0e695c48d7f1e7f925632c81692` (observed)
- The cutting work is done by a separate program, `BinExe/CutSpoolerVm3.exe`, whose own source path is
  still inside the reference binary: `D:\@SRC\Prj\test\cutting\CutSpooler\vmPlotterDriver.pas`
  at bytes 0x93198b (observed, evidence `ev_1ed40f2d284e8a9e0d51fe4476c43dc1a5af80867a2d4cda18bfedf45d1eb737`).
  So the cut code is a "plotter driver" unit, and the driver's language is data-driven, not hard-coded.
- Interface names in the resource data: `vmPlotterDriver`, `XvmPlotterManager`, `BladeOffsetUtils`,
  `Summa3Port`, `TBladeListFrm` ("Blade Settings Library", "Select Blade Preset"), `comboPlotters`,
  "Vinyl Cutter (Plotter)", "No Vinyl Cutters detected...", "Cutting Force", "Cutting Speed",
  "Blade Offset", "Overcut", "Vinyl Width", "Vinyl Length", "Launch Vinyl Spooler",
  "Build Vinyl Usage Report", "Cutting Presets". (observed, evidence `ev_ba8052c36477f88a64a1356c37426677bca942dc76e430e10a0acb2831da0c63`, `ev_ddd918f39e170ef7514e2c18ca87d6a599f1aa75063c5760ec4e585efaf03a7f`)

## 2. Cutter models (which machine is which language)

From `System/Data/cuttermodels.dat` (observed, evidence `ev_8302e2ea6f544008fbf3622f06881a3bfbdcac5c57b72e60ca88b8526416db8d`), one row per model:
`name  base-driver  brand  model  width_mm  extra  family`

| model | base driver | width mm | extra param |
|---|---|---|---|
| KI-720 | ECut_DB9600_base | 630 | 208 |
| **KI-720A** | **ECut_D-B_base** | **630** | **208** |
| KI-375A / KI-870A / KI-1350A | ECut_D-B_base | 285 / 780 / 1260 | 208 |
| KH-375…KH-1350, KI-375…KI-1350, D-375…D-1350 | ECut_DB9600_base | 285…1260 | 208 |
| B-375…B-1350 | ECut_D-B_base | 285…1260 | 208 |
| AB-450/720/1350, AS-720/1350 | ECut_AB-AS_base | 360…1260 | 96 |

Key point for the person: **the "A" models are a different language than the plain ones.**
KI-720 speaks the HPGL-style driver at 9600 baud; **KI-720A speaks DMPL at 38400 baud.**

The `208` (96 for AB/AS) column is a per-model machine parameter; no unit is written anywhere in the
files, so it is kept as a plain parameter and is not used for anything (observed value, unknown meaning).

## 3. The KI-720A driver (ECut_D-B_base.dat) — the important file

`System/Data/ECut_D-B_base.dat` (observed, evidence `ev_080ed344163904bc1707161efdb5b94c332597ca53d8d9ec67dd3e6e4ceaf34c`)

Emulation name: `DMPL`

| field | value in the file | meaning |
|---|---|---|
| HE (start) | `;:H A L0 ECN U SP1;` | sent once before cutting |
| PU (pen up) | `U ` | |
| PD (pen down) | `D ` | |
| MC (move) | `U U%.0f,%.0f/_` | move to a point (two `U` words) |
| LC / PC (draw) | `D%.0f,%.0f/_` | cut a line to a point |
| SC (speed) | `V%.0f;` | cutting speed |
| FO (force) | `@ @ ` | blade force command (see note) |
| FD (finish) | *(empty)* | |
| XU / YU / FU | `40` / `40` / `40` | 40 machine units per mm (0.025 mm steps) |
| macro Reset | *(empty)*; the built-in fallback in the binary is `!PG;` | |
| macro Test_Area | `;:H A L0 ECN U SP1;/_U/_U(MAXFREE)/_D(MAXFREE1)/_U/_U0,0/_U/_U(MAXFIXED)/_D(MAXFIXED1)/_U/_U0,0/_@/_@/_` |
| macro Width_Test | `;:H A L0 ECN U SP1;/_U/_U0,0/_U/_U(MAXFIXED)/_D(MAXFIXED1)/_U/_U0,0/_@/_@/_` |
| serial port line | `\\.\COM3,<baud=38400 flow=cts/rts parity=n data=8 stop=1>` | COM3, 38400 baud, 8 data bits, no parity, 1 stop bit, hardware CTS/RTS flow control |
| other numbers on the settings line | `0.00100000004749745  0.2  0.2` | a scale factor (0.001) and two 0.2 values; the 0.2 pair sits where blade offset and overcut are shown in the interface — taken as their defaults (derived) |

`_` in a template is a command terminator; the DMPL sample file uses plain line endings, so the rebuild
makes the terminator a setting (CR by default).

Force note: the template is literally `@ @ `. How many `@` characters the value replaces is not written
down anywhere, so the rebuild sends one `@` + the force number and lets you edit the template in the app.
(estimated)

## 4. The plain KI-720 driver (ECut_DB9600_base.dat) — kept as a second preset

observed, evidence `ev_e9836f0609ce56e205690533fe6ae8fb28ec6b0d97b1a4788607d14bbce27df0`

- emulation `HPGL`, start `IN;PU0,0;PD1,1;PU0,0;`, move `PU%.0f,%.0f;`, draw `PD%.0f,%.0f;`,
  speed `VS%.0f;`, finish `PG;`, units 40, serial `\\.\COM3,<baud=9600 flow=cts/rts parity=n data=8 stop=1>`
- macro `Test_Area=IN;PU(MAXFREE);PD(MAXFREE1);PU0,0;PU(MAXFIXED);PD(MAXFIXED1);PU0,0;@ @`
- buffer hints `JK_COM_BUFFER_MAX=31`, `JK_COM_BUFFER_PREF=31`

AB/AS driver (`ECut_AB-AS_base.dat`, evidence `ev_b205b831675df1d10a8dee061fc4ee665c00d15f88c6a51ec77f4dd76c08e086`): HPGL, 38400 baud, start `JKARMS;IN;`, finish `PG;`, arms scan macro `JK_SCAN=TB25,(X),(Y);CT1;`.

## 5. Words the driver code swaps in (reference binary bytes at 0x931860)

observed, evidence `ev_1ed40f2d284e8a9e0d51fe4476c43dc1a5af80867a2d4cda18bfedf45d1eb737`:
`TOOL`, `(h2)`, `FORCE`, `SPEED`, `UPSPEED`, `FEED`, `(MAXFREE)`, `(FREELENGTH)`, `MAXFIXED`,
`MAXFREE`, `MAXFIXED1`, `MAXFREE1`, `FIXEDWIDTH`, `FREELENGTH`, `FIXEDWIDTH40`, `FREELENGTH40`,
`SKMM_GFXY`, `GF%d,%d; `, `GRAPHTEC_MARKS`, `SUMMA_MM`, `GCC_MARK_GAP_X`, `GCC_MARK_GAP_Y`, `SUMMAXDIST`,
`SUMMAXN`, `MARKOPTION`, `JK_MP`, `GENERIC_EW`, `GENERIC_EH`, `GR_MULTIARMS_QTYGAP`, and the error text
"The Driver Settings are not correct..Field: ".

Built-in HPGL templates (bytes at 0x92fb80, evidence `ev_e40f8ff24f82286d4ffde2e4f2277911a284182604e349f668ffb5135ce2b389`):
`HPGL`, `PU;PA%.0f,%.0f`, `;PD%.0f,%.0f`, `,%.0f,%.0f`, `;`, `PU;`, `PD;`, `FS%.0f;`, `VS%.0f;`,
`!ST0;`, `!ST1;`, `!PG;`, `IN;(TOOL)(FORCE)(SPEED)(UPSPEED)PU;PA0,0;`, `PU;(FEED)`,
`Test_Area=IN;PU(MAXFREE);PD(MAXFREE1);PU0,0;PA(MAXFIXED);PD(MAXFIXED1);PU0,0;PG;`
The constructor that fills them in (`sub_92fad8`, lifted pseudo-code evidence
`ev_987b7e5628825702e2598b293eb7c233fded54d1acd9d709e7311c8e26ecdf50`) sets three numbers at object
offsets 0x14/0x18/0x1c to 1.0, 40.0 and 40.0 — the 40.0 matches XU/YU (derived).

Read from that: `(MAXFREE)`/`(MAXFIXED)` are coordinate pairs and `(MAXFREE1)`/`(MAXFIXED1)` are the far
ends of the two test lines, so the rebuild substitutes
`MAXFIXED = media width x 40 units`, `FREELENGTH = media length x 40 units` (derived).

## 6. Real cut files shipped with the reference

`BinExe/CutSamples/HPGL_ABS.PLT` (evidence `ev_cc4842858eb8186c52c603ad298f41f3dbc56fd68d4b6b18fc04ca91ed3d6696`):
`PU;PA2232,8840;` then `PD…;` — absolute moves, 40 units per mm ⇒ a 101.6 x 216 mm box (A4 long edge).

`BinExe/CutSamples/DMPL_ABS.PLT` (evidence `ev_ed3c7f9e0bc75a1e7c53f682237c55c3ff84b3d00790a952e3778c4e88b81173`):
same shape starting `;:H A L0 EC1 V18;` then `U2232,8840;`, `D…;` ⇒ **speed 18** for the DMPL language (observed sample value).

Note on the start line: the sample file uses `EC1` while the driver file's start template uses `ECN`.
The rebuild keeps the driver file's text as the default and lets it be edited in the app, because the
difference (which cut mode the digit selects) is not explained anywhere in the files we read.
The sample also proves the terminator the machine accepted was `;`, which is why the app substitutes
the driver file's `_` marker with `;`. (observed / derived)

## 7. USB identity of the cutter box

`BinExe/CutSpoolerVm3.ini` (evidence `ev_3aacb4edd426e5a060d252a4ebe4d9ab761cdb2d48a5ef012661a4acfdd3fe30`):
port name `Vinyl Cutter`, and two USB matches `vid_0483&pid_5750#demo_1.000` and
`vid_0483&pid_5750#stm3210` ⇒ the cutter shows up as an STM32 USB-to-serial device (vendor 0x0483,
product 0x5750). On Linux that is `/dev/ttyACM0` or `/dev/ttyUSB0`. (observed / derived)

## 8. Cutting behaviour copied into the rebuild

- "Cut inner shapes first": the reference's own tooltip — "the holes inside each shape will be cutout
  first, ideal for cutting cardboard, etc." (observed, string at 0xe9914e).
- Too-big warning: "Artwork Too Big! The artwork is too big to fit onto the current vinyl width."
  (observed, string at 0xf981d3)
- Nesting: "Nest all groups in current color to save vinyl." (observed, string at 0xf03f26)
- Blade offset / overcut are per-preset values in a library ("Blade Settings Library",
  "Select Blade Preset", checkboxes "Blade Offset", "Cutting Force", "Cutting Speed") (observed).
- Crop-mark shapes for contour cutting are listed in `System/Data/CropMarks.ini`
  (evidence `ev_c72bc02ac9eeb99b767c5e873db4362ba32b82c44d9dec31fafd475f6f27dc23`); the plain
  "Crop Marks" entry uses 10 mm lines placed 5 mm outside the design, force 1, thin marks at 0.2 (observed).

## 9. Crop / registration marks (added after the first check round)

The reference's `Crop Marks` entry (CropMarks.ini, evidence
`ev_c72bc02ac9eeb99b767c5e873db4362ba32b82c44d9dec31fafd475f6f27dc23`) reads, in its own shorthand:
`1 LW … T L -5 DX -10 HL L -5 DY -10 VL … T R 5 DX 10 HL … B L … B R …` and then a second pass at
`0.2 LW`. Read as geometry: at each of the four corners of the design, a horizontal arm and a
vertical arm, **10 mm long**, starting **5 mm outside** the design, in four mirrored directions
(`T L`, `T R`, `B L`, `B R`), with the marker force of `1 LW` and a thin repeat pass at `0.2`
(observed shape, derived reading of the shorthand).

The rebuild implements that as `crop_marks()` in `src/plotter.rs`: eight two-point strokes (two per
corner), emitted after the design with the mark force, skipped if a mark would fall off the sheet.
The arm length (10 mm) and offset (5 mm) are the reference's numbers; the force of 1 is its number too.

## 10. What the rebuild does with this

- Presets: **KI-720A over USB (STM3210 board, HPGL on the printer device)** first, because that is how the
  person's machine presents itself; then **KI-720A (DMPL, 38400 8N1 CTS/RTS)** from the reference's own
  driver file, KI-375A/KI-870A/KI-1350A/B-series (DMPL), KI-720 (HPGL 9600) and Generic HPGL.
  Every command template is editable, exactly like the driver files.
- Units: 40 per mm, coordinates sent as whole units, Y measured up from the media origin, matching the
  shipped sample files.
- Blade-offset compensation for closed shapes: the knife-centre path is offset outward by the offset
  amount and corners are extended along the bisector (`offset / sin(interior/2)`, capped so sharp corners
  do not spike). Overcut extends the entry and exit of a closed shape. **The formula is estimated**
  (the reference's routine was not reached by the decompiler; see the unknown list), the 0.2 mm values are
  its defaults.
- Cut order: innermost shapes first, then grouping per pen/colour.
- Test cut and width test buttons that use the reference's macro text with the substitutions above.
- Output: send straight to the device (a USB printer device or a serial port, whichever the port name is),
  or save a `.plt` file for the file-based route the reference also has (`CUR=U_Disk` in the driver file).

## 11. Canvas editing the person asked for (and what the reference shows)

The canvas work below was requested by the person during the rebuild. The reference's drawing and font
capability has since been checked, and it lines up: it imports GDI font calls
(`CreateFontIndirectA/W`, `AddFontResourceA`, `GetGlyphOutlineA/W`, `TextOut`/`ExtTextOut`) and GDI+, and its
resource strings name an SVG loader (`SVG_Class`, `BSVG_Loader_Class`, `wSVG_Utils`, `LoadSVGDoc`,
"load svg"), so real font text and SVG input are capabilities the reference had too
(`ev_d26566e1f2cf552c08ee84f80e27d121782b9cd1513892dcc95811ce0f68bcfa`,
`ev_c7a966e50c63f8770c492e798a70d3ea514ebb311d15fc1e40847b95c07b01c8`). Its menu strings also carry
"Undo (Ctrl+Z)", "Redo (Ctrl+Y)" and "Select All" (`ev_6430a90277de264047667081bce3dbb588493e63c5476e6b86ecb8ce6a548bae`),
so those commands are the reference's too. What is *not* proven is the detail of how any of them behaved -
which fonts it listed, how its SVG loader treated a path, how far its undo history went, whether it drew
corner handles or walking dashes. The rows below describe the rebuild's own behaviour.

| Feature | How the rebuild does it | Where the number comes from |
|---|---|---|
| Vinyl centred in the view | the media is fitted into the drawing area (94% of the smaller side, zoom clamped to 0.15..25) on the first frame, and it is put back in the middle whenever the drawing area changes size (window resized, a panel opened, a new vinyl size typed in) | person's request |
| Picking a shape up on the button press | the press itself hit-tests the shapes (topmost first, 2 mm tolerance); a drag is not needed to select. Pressing a shape that is already part of a bigger pick keeps the whole pick, so all selected shapes drag together; pressing a shape outside the pick drops the pick and selects only that one | person's request |
| Moving several shapes at once | while a picked shape is dragged, every shape in the pick moves by the same amount, one Undo entry for the whole drag | person's request |
| Text selectable like any other shape | a text shape's box is the real extent of its cut lines, not the nominal size box | person's request |
| Text previewed under the mouse | the Text tool draws the actual cut lines of the current word at the cursor in the selection colour, before it is placed | person's request |
| Resize by corner handles | four dots at the corners of the selection. Every selection box is built by mapping its two opposite corners through the same screen mapping and then sorting them, because the design's Y grows upwards while the screen's grows down: built in drawing order the box comes out inside-out and a "bottom" handle ends up wired to the top edge, which is what squeezed the height to nothing. On the press the box the shapes have at that moment, and a copy of the shapes themselves, are both captured; each move puts the shapes back and resizes them to the new box in one go, and the mouse keeps the little offset it had from the dot, so nothing jumps and nothing stacks up (text rescales with its real width recomputed) | person's request; the flip is the rebuild's own arithmetic |
| Picking many shapes by dragging | pressing on empty vinyl starts a rubber-band box: it is drawn as a shaded rectangle with walking dashes that follows the mouse, and on release every shape whose box it covers becomes the pick. Holding Shift while clicking a shape, or releasing a rubber-band box, adds to or takes away from what is already picked | person's request |
| Mirroring what is cut | a "Mirror the cut" choice in Cut options - not mirrored / left-right / top-bottom / both ways. The flip is applied once, after blade offset and overcut have been worked out in the design's own orientation, about the middle of the sheet: a point `x` becomes `sheet width - x`, `y` becomes `sheet height - y`. Used when vinyl is cut face-down, or when a design must read right way up after being ironed onto transfer tape | the reference has the same pair of choices: the UTF-8 strings "Mirror x" (at 0xa4c9e1) and "Mirror y" (at 0xa575a4), the same pair in UTF-16 (0xb13c4a, 0xb13d5e), and a control named `stcMirror` sitting next to `stSeparateByColor` (at 0xa74e40) (`ev_7ba061de42867b8f863fcfa310d2632ae408953fc67dc95de6ab74a1d3d52d1b`, `ev_9eccb12356c5592393cf20bcd224152ba7d5929738c28d3830333c54f481abc8`, `ev_d726a681a6d0e12c2851f40fc47744ee17628845d7dfca8351f417640078d579`, `ev_be5a589c7766a48177575a5ec3f7bc454e0824de2a27d68a3ba25141f7c05bf6`, `ev_243bdb24427c301189d241f72c93253fb503290131d281d4f913e4cb3915a0a1`). A first byte search for "irror" found nothing, because the strings are stored in UTF-16 as well (`ev_a2394a8b06380026a0126060dc53892be49c3fc841037b6c289a4fab06b1335e`). No number goes with it: which of its own sheet axes each flip was about, and what its setting defaulted to, were not recovered, so nothing is added to `mechanics.json` |
| Sliding the vinyl about | only the middle mouse button (the scroll wheel) drags the vinyl; a left drag over empty vinyl draws the rubber-band selection box instead | person's request |
| Undo / redo | a stack of whole design snapshots, capped at 60; every add, delete, move, resize, import and clear pushes one | the reference's own menu: "Undo (Ctrl+Z)" / "Redo (Ctrl+Y)", tip "Undoes the last operation" / "Redoes the last undo operation" (`ev_6430a90277de264047667081bce3dbb588493e63c5476e6b86ecb8ce6a548bae`); the 60-deep history is the rebuild's own choice |
| Select all | a toolbar icon, Ctrl+A, and "Select all" in the right-click menu | the reference has a "Select All" menu item (same evidence); the shortcut and icon are the rebuild's own |
| Selection shown as walking dashes | dashes offset by time, drawn over each selected shape and over the group | the rebuild's own choice |
| One settings panel holding vinyl size, cut options and colours | a toolbar button (three sliders) opens a panel on the right with three fold-up sections: Vinyl size, Cut options, Colours / cut presets; the driver settings keep their own button beside it | the rebuild's own arrangement; the reference's window layout was never examined |
| Saving the cut job | the export button asks for a place to write: the desktop's own save dialog when there is one, otherwise the built-in chooser set to `.plt` names; the file is named after the design, not fixed to `cut.plt` | person's request; the reference's own open dialogs show it used standard file dialogs (`ev_9f1478c1c21304ff701ff2e761776e79ae4377789de04a726873ec49550fb9eb`) |
| Rulers on all four sides of the canvas | strips above, below, left and right of the drawing area, numbered in the vinyl's own millimetres: 0 sits exactly on the sheet's left and bottom edges, and its real width and length are written in red at its far edges, so the numbers land on the same 10 mm grid drawn on the sheet. The step between numbers follows the zoom (about 45 window points apart, on steps a real ruler would use: 1, 2, 5, 10, 20, 50, 100 mm), numbers too close together are dropped, and a red bar along each strip shows which part of the ruler the sheet itself covers. The marks are drawn from the same maths the canvas uses, and `--self-check` proves the step is tidy, that numbers stay readable at every zoom, that the count runs 0 to the sheet's own size and that the numbers line up on the sheet's edge | person's request; the reference's own ruler feature was never examined, so nothing here is claimed from it |

### Proving the canvas maths without a window

Because centring, group moves, resizing, mirroring and the rulers are easy to get silently wrong, the rebuild can
check them with no window at all: `--self-check` runs the same maths the canvas uses (the fit, the
re-centre after the area changes, moving every picked shape, growing and shrinking a picked group,
where the four handles sit, which edge a pulled handle really moves and that a repeated move does not
stack up, which shapes a rubber-band box covers, that mirroring turns every cut point into
`sheet width - x` / `sheet height - y`, and that the ruler numbers go on tidy steps, stay far enough
apart to read at every zoom, count from 0 to the vinyl's own size and line up exactly on the sheet's
edge) and prints one line per check, exiting non-zero if any fails.
Mirroring can also be seen in the commands themselves: `--dump-commands out.txt --mirror 1` writes the
flipped job, and its coordinates read `25200 - x` against the unmirrored file (630 mm x 40 units per mm).
This proves the arithmetic; it is not a test of mouse handling in the live window.

Because these are rebuild choices, the only values from them that are recorded in `mechanics.json` are
marked as estimates (snapshot history depth, handle touch size, pick tolerance).

## 12. How the cutter is really plugged in (person-reported hardware)

**Reported by the person, not read out of the reference program.** The cutter uses an STM32F103-class
board (they call the chip "STM3210"), the same class found in Vevor, Redsail, Refine and most other
Chinese vinyl plotters, and on Linux it creates a **USB printer device at `/dev/usb/lp0`** - not a
serial/`tty` port. Their proof is a plain HPGL string written straight to that device:

`echo "IN;PU0,0;PD1000,0;PD1000,1000;PD0,1000;PD0,0;PU0,0;" > /dev/usb/lp0`

What that tells us, and how the rebuild follows it:

| Fact from that command | What it means | In the rebuild |
|---|---|---|
| written to a printer device | no baud rate, no 8N1, no CTS/RTS to set | the first preset reports "USB printer, no baud rate"; the port layer skips every serial setting when the device is not a `tty` |
| `IN;` | HPGL initialise, not the DMPL `;:H A L0 EC1 ...` header | that preset speaks HPGL (`IN;`, `PU`/`PD`, `VS`, `FS`) |
| `PU0,0;PD...;` | pen up / pen down with **absolute coordinates inside the command** | move `PU%.0f,%.0f;`, draw `PD%.0f,%.0f;` (the DMPL preset keeps the reference's `U2232,8840;` / `D4264,8840;` form from `CutSamples/DMPL_ABS.PLT`) |
| 1000 units for the square | at 40 units per mm that is a 25 mm square | units stay 40 per mm; the test cut is a 25 mm square |
| nothing after the last `;` | semicolon-terminated commands, no extra end block | terminator `;`, finish `PU0,0;` |

The reference program's own settings file names USB id **`vid_0483&pid_5750`** for the entry called
"Vinyl Cutter" (`ev_3aacb4edd426e5a060d252a4ebe4d9ab761cdb2d48a5ef012661a4acfdd3fe30`). `0483` is
STMicroelectronics, which agrees with an STM32 board - though the reference reaches that box over a COM
port ("Vinyl Cutter", 38400 8N1 CTS/RTS in `ECut_D-B_base.dat`) rather than a printer device. So the
rebuild keeps both links: HPGL to the printer device, DMPL to a serial port.

Still unknown, and only a test cut can settle it: whether this particular box also accepts DMPL. The
rebuild can send either, and either can be saved to a file first.

### Checking the link without opening a window

Because no plotter was plugged in during the rebuild, the two failure paths had to be readable rather than
silent. These were run here:

* `--probe-port <path>` - says which candidate ports exist right now, whether the given path can be opened,
  and whether it behaves as a serial port (baud rate applies) or as a USB printer device (none does).
  On this machine it reported `ports present now: /dev/ttyS0` and refused `/dev/usb/lp0`, which is honest:
  nothing is attached here.
* `--send <path>` - builds the demo job and writes it straight to the device, saving the same bytes to
  `cut.plt` so they can be inspected or replayed. Against an ordinary file it reported `sent 1205 bytes`.
* `--dump-commands <file> [--driver N] [--crop-marks]` - the bytes only, no device at all. Driver 0 (USB
  preset) starts `IN;VS18;FS120;PU1760,2160;PD1360,2400;...PU0,0;`; driver 1 (the reference's DMPL file)
  starts `;:H A L0 ECN U SP1;V18;@ @ U U1760,2160;D1360,2400;...`.
