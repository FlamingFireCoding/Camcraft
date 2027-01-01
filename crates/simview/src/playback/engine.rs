//! The two threads of the 3D playback (#2587), driven by a poll that
//! never waits: the sim crate's worker cuts to the playhead, and the
//! tracer draws the newest cut. Either one's failure is kept by name.
//! Provenance: our own glue over `camcraft_sim::play_worker`.

use std::sync::Arc;
use std::thread::Builder;

use camcraft_sim::geometry::Point3;
use camcraft_sim::play_worker::{PlayFrame, PlayWorker};

use super::{Camera, Face, Picture, Playback, Shot, Tracer, Turn};

/// The worker that cuts. Its drop joins its thread, and a stock that is
/// being built does not read the stop flag, so that takes seconds: it is
/// dropped on a thread of its own, and no caller waits.
struct Detached(Option<PlayWorker>);

impl Drop for Detached {
    fn drop(&mut self) {
        let Some(worker) = self.0.take() else { return };
        // A spawn that fails drops the closure, and the worker in it, here:
        // the caller then waits for the join. No thread is left to hand it to.
        if let Err(e) = Builder::new().name("playback-close".to_owned()).spawn(move || drop(worker)) {
            eprintln!("camcraft-sim: the thread that closes the playback did not start: {e}");
        }
    }
}

/// The machine at one place of the playhead, as the picture needs it.
#[derive(Clone, Debug)]
pub struct Placed {
    /// The faces to draw, where the machine is drawn.
    pub machine: Option<Arc<[Face]>>,
    /// The part of the tool that cuts.
    pub flute: Vec<Face>,
    /// As [`Shot::travel`].
    pub travel: Point3,
}

impl Placed {
    /// No machine and no tool, and an eye that goes with the stock.
    pub const NONE: Self = Self { machine: None, flute: Vec::new(), travel: Point3::ZERO };
}

/// What tells one shot from another.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Asked {
    at: usize,
    frac: u64,
    camera: Camera,
    travel: Point3,
    size: (u32, u32),
    quick: bool,
    machine: bool,
}

impl Asked {
    fn of(p: &Picture) -> Self {
        Self { at: p.at, frac: p.frac.to_bits(), camera: p.camera, travel: p.travel, size: (p.w, p.h), quick: p.quick, machine: p.machine }
    }
}

pub struct Engine {
    worker: Detached,
    tracer: Tracer,
    /// How the part stands at each move.
    turns: Vec<Turn>,
    frame: Option<PlayFrame>,
    /// What the last shot asked for.
    sent: Option<Asked>,
    picture: Option<Picture>,
}

impl Engine {
    /// # Errors
    /// A thread that could not be started.
    pub fn spawn(playback: &Playback) -> Result<Self, String> {
        // Wrapped at once: a tracer that does not start drops it too.
        let worker = Detached(Some(PlayWorker::spawn_ahead(playback.inputs().clone())?));
        Ok(Self { worker, tracer: Tracer::spawn()?, turns: playback.turns().to_vec(), frame: None, sent: None, picture: None })
    }

    /// The pixels that a quick picture has time for on this computer.
    #[must_use]
    pub fn quick_pixels(&self) -> u32 {
        self.tracer.quick_pixels()
    }

    /// Ask for a `w` x `h` picture from `camera` with the stock cut to the
    /// playhead, and take what is ready. A new picture answers `true`.
    /// `quick`: the eye or the playhead moves. `placed` gives the machine at a
    /// place of the playhead.
    ///
    /// # Errors
    /// The refusal or the loss of either thread. Drop the engine then.
    pub fn drive(&mut self, at: usize, frac: f64, camera: Camera, ((w, h), quick): ((u32, u32), bool), placed: impl Fn(usize, f64) -> Placed) -> Result<bool, String> {
        let Some(worker) = &self.worker.0 else { return Err("the playback worker is closed".to_owned()) };
        worker.request_at(at, frac);
        if let Some(frame) = worker.take() {
            self.frame = Some(frame?);
        }
        let mut new = false;
        if let Some(picture) = self.tracer.take() {
            self.picture = Some(picture?);
            new = true;
        }
        if let Some(frame) = &self.frame {
            // At the playhead of the cut stock, not at the newer one asked for.
            let Placed { machine, flute, travel } = placed(frame.at, frame.frac);
            let want = Asked { at: frame.at, frac: frame.frac.to_bits(), camera, travel, size: (w, h), quick, machine: machine.is_some() };
            if self.sent != Some(want) {
                let turn = self.turns.get(frame.at).or(self.turns.last()).copied().unwrap_or(Turn::NONE);
                self.tracer.request(Shot { stock: Arc::clone(&frame.view), turn, camera, travel, quick, w, h, at: frame.at, frac: frame.frac, machine, flute });
                self.sent = Some(want);
            }
        }
        Ok(new)
    }

    /// The newest picture.
    #[must_use]
    pub fn picture(&self) -> Option<&Picture> {
        self.picture.as_ref()
    }

    /// Whether a later [`Engine::drive`] with the same playhead, camera
    /// and size can give something new.
    #[must_use]
    pub fn busy(&self) -> bool {
        let drawn = self.picture.as_ref().map(Asked::of);
        self.worker.0.as_ref().is_some_and(PlayWorker::needs_poll) || drawn != self.sent
    }
}
