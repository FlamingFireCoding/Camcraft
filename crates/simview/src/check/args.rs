//! The command line of `camcraft-sim check` (#2586): each value is read
//! and refused by name here, before any file is judged.
//! Provenance: our own command line; G54..G59 are the RS-274/NGC work
//! offset words. The T map of `--tools` is in `tmap`.

use std::collections::BTreeMap;

pub use super::tmap::{HoleTool, ToolSpec};

pub const USAGE: &str = "\
camcraft-sim check - judge a posted 3-axis G-code file (headless)

USAGE:
    camcraft-sim check <file.nc> --stock <box> --tools <T map> (--post <file.cps> | --dialect <name>)
                       [--machine <file.mch>] [--wcs G54=x,y,z]... [--fixture <box>]... [--no-fixture]
                       [--cell <mm>] [--start x,y,z] [--passive-m <M codes>]
                       [--indexed-a +X|-X | --continuous-a +X|-X]
                       [--comp radius|wear] [--length-comp program|machine]
    camcraft-sim check <file.nc> --job <directory|project> (--post <file.cps> | --dialect <name>)
                       [--setup <name>] [--machine <file.mch>] [--wcs G54=x,y,z]... [--cell <mm>]
                       [--start x,y,z] [--passive-m <M codes>] [--comp radius|wear]
                       [--length-comp program|machine]

    --job      the sim job of one setup, which gives the stock, the tools, the workholding
               and the work offset: a camcraft.sim-bundle.v1 directory in the setup frame, or
               a .cc or .camproj project (the camcraft-cli beside camcraft-sim writes the job
               to a temporary folder, and it is removed). --stock, --tools, --fixture, --continuous-a,
               --no-fixture and --indexed-a are refused with it, and so is a program that
               uses another work offset than the job's, or G10, G52 or G92. What
               the job does not state exactly is named as not judged (a tool with
               no holder, no workholding or a partial list of it). Exit 0 does not say that
               the program matches the job's planned toolpaths or spares its part: neither
               is compared
    --setup    the setup of the project; needed when it has more than one
    <box>      x0,y0,z0,x1,y1,z1 in mm, in the frame of the program's first work offset.
               A seventh word `round-x`, `round-y` or `round-z` makes the stock a cylinder
               along that axis that fills the box, which must then be square across it.
               --stock <file.stl> gives the stock as a closed mesh, mm, in the same frame.
               A round stock along X or Y and a mesh stock are read plane by plane, and a
               straight plunge into one is named as not judged
    <T map>    T1=6,T2=10:ball,T3=8:flute=20:holder=40x50:shank=8x30,T4=6:probe
               the diameter in mm, then optional words: `ball`, `probe`, `flute=<length>`,
               `shank=<diameter>x<length>`, `holder=<diameter>x<length>`,
               `center-cut` or `no-center-cut` (the tool has an edge at its centre, or has
               none; a `ball` tool has one). A straight plunge into material by a tool
               that states neither is not judged
               the end of the cutter is one of `flat`, `ball`, `corner=<radius>` (a bull
               nose) and `point=<angle>` (a drill: the angle of its point in degrees; it
               has an edge at its centre). A tool that states no end is cut as a flat
               end, which removes more stock than a drill point or a bull corner: a note
               names each such tool that the program uses
               a tool that follows a hole that another tool made states its kind: `tap`,
               `reamer`, `bore` (a boring bar), `counterbore` or `thread-mill`. It has no
               edge at its centre: its straight plunge is a finding only where material
               stands at its centre, and the depth is not judged against its flute
    --post     the post's manifest gives the dialect, units, work offsets and kinds served
    --post none  no CamCraft post wrote the program (a program of other CAM software).
               The post check is then a note: the units and the work offsets are not
               compared with a post, and --dialect names the dialect. With --dialect and
               no --post the post check is not judged, and the exit is not 0
    --dialect  rs274, linuxcnc, fanuc, haas, tormach, grblhal, tinyg or carvera (overrides the post's)
    --machine  the machine file: travel limits and the machine model (its URDF model
               where the file states kinematics.default.urdf, else a generated one)
    --wcs      the machine position of a work offset (one for each offset): where the
               spindle nose is when it is at the zero of the offset. The run adds the
               whole length of each tool (flute, shank and holder of --tools) in Z
    --fixture  a fixture box, in the frame of the stock: a vise, a clamp or the table.
               The fixture law judges the tool, its shank and its holder against each box
    --no-fixture  nothing but the stock stands in the work area. Without this word and
               without a --fixture the fixture law is not judged, and the exit is not 0.
               It is refused with --fixture
    --cell     the stock grid cell in mm (default: from the smallest tool)
    --start    the tool tip before the first move, in mm, in the frame of its work offset;
               without it (or when the first move is not a G0 or G1 in G90 that states
               X, Y and Z) the first move sweep is not judged, and the exit is not 0
    --passive-m  machine M codes that move no axis, such as 10,11 or M10,M11 (a clamp,
               a door); each one is kept and moves nothing. A code that the parser
               reads (M0 to M9, M30, M88, M89) or M98/M99 is refused
    --indexed-a  the machine has an indexed A axis about X, through the work offset's
               Y0 Z0: +X (or X) for the ISO 841 sense, -X for the reversed one. An A word
               alone on a block turns the part. The moves cut at an A index other than 0
               are judged on the stock in the part frame (--stock states the part at A0)
               and against the X, Y and Z travel at their program words; the fixtures and
               the machine model are not judged on them
    --continuous-a  as --indexed-a, for an A axis that also turns while the tool moves: an
               A word can stand beside X, Y and Z on a G0 or G1 line, also under G93. The
               line is judged as short moves on the part, each with the tool at the middle
               of its turn (at most 1 degree). Its feed, the travel of A, the fixtures and
               the machine model are named as not judged. A is a straight count of degrees:
               A350 to A10 turns back by 340, and a machine file with a rollover A is refused
    --comp     what the D register of a G41/G42 program holds; D<n> belongs to T<n>:
               radius (control: D<n> is the --tools radius of T<n>, the program is the
               contour) or wear (the program is the cutter-centre path, D<n> is 0). Without
               it a G41/G42 program is refused: the two readings cut a full radius apart
    --length-comp  how the machine gets the length of a tool: program (the program turns
               the compensation on with G43 H<n>, where n is the T number; the default) or
               machine (the machine sets the length with no word of the program: a tool
               setter, a sender that measures each tool, or a work Z that is set with each
               tool; the default of grblhal, tinyg and carvera). With program, each Z that
               a called tool goes to with the compensation off, or with the H of another
               number, is named as not judged: the tip is not where the run reads it

EXIT:
    0  each check ran and passed. This needs --start, --machine, a --wcs for each work
       offset of the program, and --post (a post, or `none`). With no --job it needs also
       --fixture or --no-fixture, and `flute=` and `holder=` for each tool of the program.
       A check that did not run names what it needs
    1  bad input (a file that cannot be read, a malformed value, a word the slice refuses)
    2  a check failed (each finding names its NC line)
    3  one or more checks were not judged (each is named)
";

/// The form that `--stock` states.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum StockForm {
    #[default]
    Box,
    /// The seventh word `round-x`, `round-y` or `round-z`: a cylinder along axis 0, 1 or 2 that fills the box.
    Round(usize),
    /// A mesh file in the frame of the program; `stock` then stays zero.
    Mesh(String),
}

/// The seventh words of `--stock`, at the index of their axis.
pub const ROUND_WORDS: [&str; 3] = ["round-x", "round-y", "round-z"];

/// The parsed command line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Args {
    pub program: String,
    pub machine: Option<String>,
    pub post: Option<String>,
    /// `--post none` (#9522): the caller states that no CamCraft post wrote the
    /// program. `post` is then `None`.
    pub no_post: bool,
    pub dialect: Option<String>,
    /// x0, y0, z0, x1, y1, z1
    pub stock: [f64; 6],
    pub form: StockForm,
    pub tools: BTreeMap<u32, ToolSpec>,
    /// Offset number (1 = G54 .. 6 = G59) to its machine position.
    pub wcs: BTreeMap<u8, [f64; 3]>,
    pub fixtures: Vec<[f64; 6]>,
    /// `--no-fixture` (#9516): the caller states that nothing but the stock
    /// stands in the work area.
    pub no_fixture: bool,
    pub cell: Option<f64>,
    /// The tool tip before the first move, in its work frame.
    pub start: Option<[f64; 3]>,
    /// Machine M codes that move no axis (`--passive-m`, #4723).
    pub passive_m: Vec<u16>,
    /// `--indexed-a` (#5091): the machine's indexed A axis about X.
    pub indexed_a: Option<camcraft_gcode::IndexedA>,
    /// `--continuous-a` (#2224): the axis of `indexed_a` also turns while the tool moves.
    pub continuous_a: bool,
    /// `--comp` (#4784): what the program's D register holds.
    pub comp: Option<camcraft_gcode::DReading>,
    /// `--length-comp` (#9518): how the machine gets the length of a tool. `None`: the dialect says.
    pub length_comp: Option<super::length::LengthComp>,
    /// `--job` (#2588): the sim job that gives `stock`, `tools` and `fixtures`, which
    /// then stay empty.
    pub job: Option<String>,
    /// `--setup`: the setup of a `--job` project.
    pub setup: Option<String>,
}

/// What the command line asks for: a run, or the help text.
pub enum Parsed {
    Run(Box<Args>),
    Help,
}

/// Read the arguments after the word `check`.
pub fn parse(args: &[String]) -> Result<Parsed, String> {
    let mut a = Args::default();
    let (mut stock, mut tools) = (None, false);
    let mut it = args.iter();
    while let Some(word) = it.next() {
        let mut value = |name: &str| it.next().cloned().ok_or_else(|| format!("{name} needs a value"));
        match word.as_str() {
            "-h" | "--help" => return Ok(Parsed::Help),
            "--job" => {
                if a.job.replace(value("--job")?).is_some() {
                    return Err("--job is given two times".into());
                }
            }
            "--setup" => {
                if a.setup.replace(value("--setup")?).is_some() {
                    return Err("--setup is given two times".into());
                }
            }
            "--machine" => a.machine = Some(value("--machine")?),
            "--post" => match value("--post")?.as_str() {
                // #9522: the word, not a file. A post file of this name is `./none`.
                "none" => a.no_post = true,
                file => a.post = Some(file.to_owned()),
            },
            "--dialect" => a.dialect = Some(value("--dialect")?),
            "--stock" => stock = Some(stated_stock(&value("--stock")?)?),
            "--fixture" => a.fixtures.push(boxed("--fixture", &value("--fixture")?)?),
            "--no-fixture" => a.no_fixture = true,
            "--tools" => {
                super::tmap::tool_map(&value("--tools")?, &mut a.tools)?;
                tools = true;
            }
            "--wcs" => {
                let (n, at) = wcs(&value("--wcs")?)?;
                if a.wcs.insert(n, at).is_some() {
                    return Err(format!("--wcs states G{} two times", 53 + u32::from(n)));
                }
            }
            "--cell" => {
                let v = value("--cell")?;
                a.cell = Some(number("--cell", &v).filter(|c| *c > 0.0).ok_or("--cell must be a positive number")?);
            }
            "--start" => {
                let v = numbers("--start", &value("--start")?, ',', 3)?;
                if a.start.replace([v[0], v[1], v[2]]).is_some() {
                    return Err("--start is given two times".into());
                }
            }
            "--passive-m" => passive_m(&value("--passive-m")?, &mut a.passive_m)?,
            "--indexed-a" | "--continuous-a" => {
                let reversed = match value(word)?.trim() {
                    "+X" | "X" | "+x" | "x" => false,
                    "-X" | "-x" => true,
                    other => return Err(format!("{word} needs +X or -X (the A axis turns about X), not {other:?}")),
                };
                if a.indexed_a.replace(camcraft_gcode::IndexedA { reversed }).is_some() {
                    return Err(format!("{word}: the A axis is given two times (one --indexed-a or one --continuous-a)"));
                }
                a.continuous_a = word == "--continuous-a";
            }
            "--comp" => {
                let v = value("--comp")?;
                let reading = camcraft_gcode::DReading::from_name(&v).ok_or_else(|| format!("--comp needs radius or wear, not {v:?}"))?;
                if a.comp.replace(reading).is_some() {
                    return Err("--comp is given two times".into());
                }
            }
            "--length-comp" => {
                let reading = super::length::LengthComp::from_name(&value("--length-comp")?)?;
                if a.length_comp.replace(reading).is_some() {
                    return Err("--length-comp is given two times".into());
                }
            }
            o if o.starts_with("--") => return Err(format!("unknown option {o:?} (try check --help)")),
            o if a.program.is_empty() => a.program = o.to_owned(),
            o => return Err(format!("one G-code file only: {o:?} is a second one (try check --help)")),
        }
    }
    if a.program.is_empty() {
        return Err("expected a G-code file (try check --help)".into());
    }
    super::job::check_options(&a, stock.is_some(), tools)?;
    if a.no_fixture && !a.fixtures.is_empty() {
        return Err("--no-fixture says that nothing stands in the work area, and --fixture states a box there: give one of the two".into());
    }
    if a.job.is_none() {
        (a.stock, a.form) = stock.ok_or("--stock is required: the stock box x0,y0,z0,x1,y1,z1")?;
        if !tools {
            return Err("--tools is required: a T map such as T1=6,T2=10:ball".into());
        }
    }
    if a.no_post && a.post.is_some() {
        return Err("--post none says that no CamCraft post wrote the program, and --post names one: give one of the two".into());
    }
    if a.post.is_none() && a.dialect.is_none() {
        let what = if a.no_post { "--post none names no dialect: name it (--dialect <name>)" } else { "name the post (--post <file.cps>) or the dialect (--dialect <name>)" };
        return Err(what.into());
    }
    Ok(Parsed::Run(Box::new(a)))
}

/// A finite number, or `None`.
pub(crate) fn number(_name: &str, s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Finite numbers separated by `sep`, exactly `n` of them.
pub(crate) fn numbers(name: &str, s: &str, sep: char, n: usize) -> Result<Vec<f64>, String> {
    let v: Vec<Option<f64>> = s.split(sep).map(|w| number(name, w)).collect();
    if v.len() != n || v.iter().any(Option::is_none) {
        return Err(format!("{name} needs {n} finite numbers separated by '{sep}', not {s:?}"));
    }
    Ok(v.into_iter().flatten().collect())
}

/// A box x0,y0,z0,x1,y1,z1 with each minimum under its maximum.
pub(crate) fn boxed(name: &str, s: &str) -> Result<[f64; 6], String> {
    let v = numbers(name, s, ',', 6)?;
    let b = [v[0], v[1], v[2], v[3], v[4], v[5]];
    if !(b[0] < b[3] && b[1] < b[4] && b[2] < b[5]) {
        return Err(format!("{name} needs x0 < x1, y0 < y1, z0 < z1, not {s:?}"));
    }
    Ok(b)
}

/// The value of `--stock`: a box, a box with a seventh word for a round stock, or a STL file.
fn stated_stock(s: &str) -> Result<([f64; 6], StockForm), String> {
    if s.to_ascii_lowercase().ends_with(".stl") {
        return Ok(([0.0; 6], StockForm::Mesh(s.to_owned())));
    }
    let words: Vec<&str> = s.split(',').collect();
    if words.len() != 7 {
        return Ok((boxed("--stock", s)?, StockForm::Box));
    }
    let word = words[6].trim();
    let axis = ROUND_WORDS
        .iter()
        .position(|w| w.eq_ignore_ascii_case(word))
        .ok_or_else(|| format!("--stock: the seventh word is round-x, round-y or round-z, not {word:?}"))?;
    let b = boxed("--stock", &words[..6].join(","))?;
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let (du, dv) = (b[u + 3] - b[u], b[v + 3] - b[v]);
    if (du - dv).abs() > 1e-6 {
        let (name, u, v) = (ROUND_WORDS[axis], ["X", "Y", "Z"][u], ["X", "Y", "Z"][v]);
        return Err(format!("--stock {name}: the box must be square across its axis, and it is {du} mm in {u} and {dv} mm in {v}"));
    }
    Ok((b, StockForm::Round(axis)))
}

/// `G54=x,y,z`: the offset number (1..6) and its machine position.
pub(crate) fn wcs(s: &str) -> Result<(u8, [f64; 3]), String> {
    let (word, at) = s.split_once('=').ok_or_else(|| format!("--wcs needs G54=x,y,z, not {s:?}"))?;
    let n = match word.trim().to_ascii_uppercase().as_str() {
        "G54" => 1,
        "G55" => 2,
        "G56" => 3,
        "G57" => 4,
        "G58" => 5,
        "G59" => 6,
        other => return Err(format!("--wcs names {other:?}: use G54 to G59")),
    };
    let v = numbers("--wcs", at, ',', 3)?;
    Ok((n, [v[0], v[1], v[2]]))
}

/// `10,11` or `M10,M11` into `out`: each item is a whole M code 0..65535.
/// The parser refuses a code that it reads itself (#4723).
fn passive_m(s: &str, out: &mut Vec<u16>) -> Result<(), String> {
    for item in s.split(',').map(str::trim) {
        let digits = item.strip_prefix(['M', 'm']).unwrap_or(item);
        let code = digits
            .parse::<u16>()
            .ok()
            .filter(|_| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
            .ok_or_else(|| format!("--passive-m needs M codes such as 10,11 or M10,M11 (0 to 65535), not {item:?}"))?;
        out.push(code);
    }
    Ok(())
}
