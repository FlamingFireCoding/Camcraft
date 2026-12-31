//! What the stand-alone simulator needs to open one posted program (#2589):
//! where its window binary is, the files of a fresh temporary folder (the NC
//! text, the script of its post and the sim job of [`crate::sim_job`]), and the
//! command line that names them. No process starts here, and the document is
//! only read.
//! Provenance: our own launch over the command line of `camcraft-sim check`
//! (`crates/simview/src/check/args.rs`), which the window binary parses too.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use flecs_ecs::prelude::World;

use crate::schema::PostRef;
use crate::setup_mount::Mount;
use crate::{model, posting, setup, sim_job, sim_launch_machine};

/// The window program (#2587). `camcraft-sim` has no window.
pub const BINARY: &str = "camcraft-sim-window";

/// The file in the launch folder that takes the simulator's error output.
const LOG: &str = "stderr.txt";

/// The simulator in `folder`, the folder of the running CamCraft.
///
/// # Errors
/// The sentence that the button's tooltip and the status line show, with the
/// path that was looked for.
pub fn locate(folder: &Path) -> Result<PathBuf, String> {
    let path = folder.join(format!("{BINARY}{}", std::env::consts::EXE_SUFFIX));
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!("{BINARY} is not installed next to CamCraft ({})", path.display()))
    }
}

/// What a posted file was made from: its setups (`""` for a document that
/// declares none) and its post.
#[derive(Clone, Debug, PartialEq)]
pub struct Origin {
    pub setups: Vec<String>,
    pub post: PostRef,
}

impl Origin {
    /// The origin of one file of a per-mount post.
    #[must_use]
    pub fn of_mount(mount: &Mount) -> Self {
        Self { setups: mount.setups.clone(), post: mount.post.clone() }
    }

    /// The origin of the file of operation `op` (one file per operation).
    #[must_use]
    pub fn of_operation(world: &World, op: &str) -> Self {
        let declared = model::find_by_name(world, op).and_then(|e| model::operation_of(world, &e)).and_then(|op| op.setup);
        Self {
            setups: setup::effective(world, declared.as_deref()).into_iter().collect(),
            post: posting::post_of_setup(world, declared.as_deref()),
        }
    }

    /// The one setup of the file; `None` for a document that declares none.
    fn setup(&self) -> Result<Option<&str>, String> {
        match self.setups.as_slice() {
            [] => Ok(None),
            [one] => Ok((!one.is_empty()).then_some(one.as_str())),
            many => Err(format!(
                "the program holds {} setups ({}) and a sim job holds one - post one file per operation to simulate it",
                many.len(),
                many.join(", ")
            )),
        }
    }
}

/// A folder of its own under the system's temporary folder, removed on drop.
#[derive(Debug)]
pub struct Folder(PathBuf);

impl Folder {
    fn new(parent: &Path) -> Result<Self, String> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
        let path = parent.join(format!("camcraft-simulate-{}-{t}-{n}", std::process::id()));
        let mut dir = fs::DirBuilder::new();
        // The job holds the project's geometry: only this user reads it.
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut dir, 0o700);
        dir.create(&path).map_err(|e| format!("could not make the temporary folder {}: {e}", path.display()))?;
        Ok(Self(path))
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The error output of the simulator so far; empty when it cannot be read.
    #[must_use]
    pub fn error_output(&self) -> String {
        fs::read(self.0.join(LOG)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) {
            tracing::warn!("simulate: the temporary folder {} stays: {e}", self.0.display());
        }
    }
}

/// A launch that is ready: the files stand in `folder`, and `args` names them.
#[derive(Debug)]
pub struct Launch {
    pub folder: Folder,
    pub args: Vec<String>,
    /// Why the machine of the setup did not go along: the simulator then draws
    /// its generic one and judges no machine.
    pub no_machine: Option<String>,
    /// Takes the error output. A file, not a pipe: the simulator can write
    /// after CamCraft closed.
    pub log: fs::File,
}

/// Write the program `text` as `file_name`, its post and its sim job to a
/// fresh folder under `parent`. The caller answers for `text`: it is a program
/// that the post gate let out, and the document did not change since.
///
/// # Errors
/// A program of several setups, a refusal of the sim job, a post script that
/// cannot be read or a file that cannot be written, by name; the folder is
/// removed then.
pub fn prepare(world: &World, text: &str, file_name: &str, origin: &Origin, parent: &Path) -> Result<Launch, String> {
    let setup = origin.setup()?;
    // The simulator reads the control's dialect from the post's file name.
    let post_name = post_file_name(&origin.post)?;
    let (_, script) = posting::script_of(&origin.post)?;
    let folder = Folder::new(parent)?;
    // A folder for each, so a program of any name overwrites nothing.
    let program = put(&folder, "nc", file_name, text)?;
    let post = put(&folder, "post", &post_name, &script)?;
    let job = folder.path().join("job");
    sim_job::export_sim_job(world, setup, &job)?;
    // A machine that cannot go along does not stop the launch: the stock, the
    // tools and the workholding are judged without it.
    let (machine, no_machine) = match sim_launch_machine::file_of(world, setup) {
        Ok(file) => (file, None),
        Err(why) => (None, Some(why)),
    };
    let args = command_line(&job, &post, machine.as_deref(), &program)?;
    let log = folder.path().join(LOG);
    let log = fs::File::create(&log).map_err(|e| format!("could not write {}: {e}", log.display()))?;
    Ok(Launch { folder, args, no_machine, log })
}

fn put(folder: &Folder, kind: &str, name: &str, text: &str) -> Result<PathBuf, String> {
    let dir = folder.path().join(kind);
    let path = dir.join(name);
    fs::create_dir(&dir).and_then(|()| fs::write(&path, text)).map_err(|e| format!("could not write {}: {e}", path.display()))?;
    Ok(path)
}

fn post_file_name(post: &PostRef) -> Result<String, String> {
    let shipped = |name: Option<&str>| {
        posting::BUILTINS
            .iter()
            .find(|(n, _)| name.is_none_or(|name| *n == name))
            .map(|(_, file)| file.0.to_owned())
            .ok_or_else(|| format!("built-in post {} is not in the registry", name.unwrap_or_default()))
    };
    match post {
        PostRef::Builtin => shipped(None),
        PostRef::Named(name) => shipped(Some(name)),
        PostRef::File(path) => Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_owned)
            .ok_or_else(|| format!("post script {path} names no file")),
    }
}

/// The arguments of the window binary: those of `camcraft-sim check` with no
/// subcommand in front.
fn command_line(job: &Path, post: &Path, machine: Option<&Path>, program: &Path) -> Result<Vec<String>, String> {
    // The simulator reads its arguments as text.
    let word = |p: &Path| p.to_str().map(str::to_owned).ok_or_else(|| format!("{} is not a text path", p.display()));
    let mut args = vec!["--job".to_owned(), word(job)?, "--post".to_owned(), word(post)?];
    if let Some(machine) = machine {
        args.extend(["--machine".to_owned(), word(machine)?]);
    }
    args.push(word(program)?);
    Ok(args)
}
