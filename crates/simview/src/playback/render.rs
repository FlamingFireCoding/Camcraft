//! The picture of the cut stock, traced on a thread of its own: the newest
//! request wins, and the UI never waits. The stock has no target here, so
//! the march classes each pixel "not judged": only its shade is used.
//! Provenance: `camcraft_sim::stock_sim`'s preview march; our own
//! latest-wins mailbox over std threads.

use std::num::NonZero;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{Builder, JoinHandle, available_parallelism};
use std::time::Instant;

use camcraft_sim::field_view::FieldView;
use camcraft_sim::geometry::Point3;
use camcraft_sim::stock_sim::preview::{Columns, LIGHT, PreviewCamera};

use super::solid::{Face, Scan, Steel};
use super::{Camera, Turn};

/// The time that a quick picture may take, in seconds. Its size follows it.
const QUICK: f32 = 0.06;
/// The pixels of the first quick picture, and the least and the most of any.
const FIRST: u32 = 320 * 240;
const LEAST: u32 = 160 * 120;
const MOST: u32 = 1 << 22;

/// One picture to trace.
#[derive(Clone, Debug)]
pub struct Shot {
    pub stock: Arc<FieldView>,
    /// How the part stands: the stock is in the part frame, the camera in
    /// the work frame.
    pub turn: Turn,
    pub camera: Camera,
    /// How far the table has carried the stock from where the camera has it
    /// (`Playback::travel_at`); zero for a camera that goes with the stock.
    pub travel: Point3,
    /// A picture for an eye or a playhead that moves: the next one comes at
    /// once. The trace of a picture that is not quick stops for a newer one.
    pub quick: bool,
    pub w: u32,
    pub h: u32,
    /// The playhead that the stock is cut to.
    pub at: usize,
    pub frac: f64,
    /// The faces of the machine at that playhead, where it is drawn.
    pub machine: Option<Arc<[Face]>>,
    /// The faces of the part of the tool that cuts.
    pub flute: Vec<Face>,
}

/// A traced picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    /// As its [`Shot`]. What is drawn over the picture uses [`Picture::eye`].
    pub camera: Camera,
    pub travel: Point3,
    pub quick: bool,
    pub at: usize,
    pub frac: f64,
    pub w: u32,
    pub h: u32,
    /// For each pixel, row 0 on top: 0 where no material is seen, else
    /// the light on it, 1 to 255.
    pub shade: Vec<u8>,
    /// Pixels that the march could not answer. No stock is drawn there, so a machine that stands
    /// behind the stock can show in one.
    pub unresolved: usize,
    /// The machine and the tool at each pixel; empty where neither was asked for.
    pub steel: Vec<Option<Steel>>,
    /// Whether the machine was asked for.
    pub machine: bool,
}

impl Picture {
    /// The eye of the picture in the stock's frame: what is drawn over the
    /// picture is placed from it.
    #[must_use]
    pub fn eye(&self) -> Camera {
        self.camera.beside(self.travel)
    }
}

/// The camera of the rows `from..to` of a frame `h` high: its rays are
/// those of the whole frame's pixels in these rows.
fn band(camera: PreviewCamera, from: u32, to: u32, h: u32) -> PreviewCamera {
    let (from, rows, h) = (f64::from(from), f64::from(to - from), f64::from(h));
    let k = (1.0 - (2.0 * from + rows) / h) * camera.tan_half_fov;
    let (f, u) = (camera.fwd, camera.up);
    PreviewCamera {
        fwd: Point3::new(f.x + u.x * k, f.y + u.y * k, f.z + u.z * k),
        tan_half_fov: camera.tan_half_fov * rows / h,
        ..camera
    }
}

/// Trace `shot`, in bands of rows on all cores but one, since the march
/// uses one thread.
///
/// # Errors
/// A camera that is not finite, an empty frame, or the refusal of the
/// preview march.
pub fn trace(shot: &Shot) -> Result<Picture, String> {
    trace_until(shot, &AtomicBool::new(false), &mut None)?.ok_or_else(|| "the picture was not finished".to_owned())
}

/// [`trace`], which stops and gives `None` when `stop` is set before the end.
/// `columns` are kept from picture to picture, while the stock is the same.
fn trace_until(shot: &Shot, stop: &AtomicBool, columns: &mut Option<Columns>) -> Result<Option<Picture>, String> {
    let placed = shot.camera.beside(shot.travel);
    let camera = shot.turn.camera(placed.preview().ok_or("the camera is not finite")?);
    // The lamp stands still over the machine, as the eye does.
    let light = shot.turn.to_part(LIGHT);
    let (w, h) = (shot.w, shot.h);
    if w == 0 || h == 0 {
        return Err("the picture has no pixel".to_owned());
    }
    let faces = || shot.machine.iter().flat_map(|faces| faces.iter()).chain(&shot.flute);
    let scan = if faces().next().is_some() { Scan::new(faces(), &placed, w, h) } else { None };
    let threads = available_parallelism().map_or(1, NonZero::get).saturating_sub(1).max(1);
    let bands = u32::try_from(4 * threads).unwrap_or(1).min(h);
    let row = |i: u32| (u64::from(h) * u64::from(i) / u64::from(bands)) as u32;
    let next = AtomicU32::new(0);
    if let Some(field) = shot.stock.stock.field()
        && !columns.as_ref().is_some_and(|c| c.are_of(field))
    {
        *columns = Some(Columns::new(field));
    }
    let columns = columns.as_ref();
    let march = || {
        let mut done = Vec::new();
        // One for each thread: a band reads much of what the band before it read.
        let mut stock = shot.stock.stock.march(light, columns);
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= bands || stop.load(Ordering::Relaxed) {
                return done;
            }
            let eye = band(camera, row(i), row(i + 1), h);
            let seen = match &mut stock {
                Ok(stock) => stock.frame(None, &eye, w, row(i + 1) - row(i), shot.stock.tol).map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            };
            let seen = seen.map(|rows| {
                let steel = scan.as_ref().map(|s| s.rows(row(i), row(i + 1), &rows.depth));
                (rows, steel)
            });
            done.push((i, seen));
        }
    };
    let mut seen: Vec<_> = std::thread::scope(|scope| {
        let others: Vec<_> = (1..threads).map(|_| scope.spawn(march)).collect();
        let mut seen = march();
        for other in others {
            seen.extend(other.join().unwrap_or_else(|panic| resume_unwind(panic)));
        }
        seen
    });
    if seen.len() < bands as usize {
        return Ok(None);
    }
    seen.sort_unstable_by_key(|(i, _)| *i);
    let mut shade = Vec::with_capacity(w as usize * h as usize);
    let mut unresolved = 0;
    let mut all = Vec::with_capacity(if scan.is_some() { w as usize * h as usize } else { 0 });
    for (_, rows) in seen {
        let (rows, steel) = rows?;
        all.extend(steel.into_iter().flatten());
        unresolved += rows.unresolved;
        let light = |(d, s): (&f64, &f32)| if d.is_finite() { 1 + (s.clamp(0.0, 1.0) * 254.0) as u8 } else { 0 };
        shade.extend(rows.depth.iter().zip(&rows.shade).map(light));
    }
    Ok(Some(Picture { camera: shot.camera, travel: shot.travel, quick: shot.quick, at: shot.at, frac: shot.frac, w, h, shade, unresolved, steel: all, machine: shot.machine.is_some() }))
}

#[derive(Default)]
struct Mail {
    wanted: Option<Shot>,
    done: Option<Result<Picture, String>>,
    stop: bool,
}

struct Shared {
    mail: Mutex<Mail>,
    wake: Condvar,
    /// Whether a request came after the picture in hand was started.
    newer: AtomicBool,
    /// The pixels that a quick picture has time for.
    pixels: AtomicU32,
}

/// The pixels for the next quick picture, after one of `drawn` pixels took
/// `took` seconds where `now` were allowed. It stays where the time is
/// near to [`QUICK`], so that the picture does not change its size all the time.
fn allowed(now: u32, drawn: u32, took: f32) -> u32 {
    let ratio = QUICK / took.max(1e-4);
    let next = if ratio < 0.7 {
        drawn as f32 * ratio
    } else if ratio > 1.5 && f64::from(drawn) >= 0.9 * f64::from(now) {
        now as f32 * ratio.min(2.0)
    } else {
        return now;
    };
    (next as u32).clamp(LEAST, MOST)
}

/// The tracing thread. Dropping it stops the thread after its picture,
/// without waiting for it.
pub struct Tracer {
    shared: Arc<Shared>,
    worker: Option<JoinHandle<()>>,
}

impl Tracer {
    /// # Errors
    /// No thread could be started.
    pub fn spawn() -> Result<Self, String> {
        let shared = Arc::new(Shared { mail: Mutex::default(), wake: Condvar::new(), newer: AtomicBool::new(false), pixels: AtomicU32::new(FIRST) });
        let inner = Arc::clone(&shared);
        let worker = Builder::new().name("picture".to_owned()).spawn(move || run(&inner)).map_err(|e| format!("the picture thread did not start: {e}"))?;
        Ok(Self { shared, worker: Some(worker) })
    }

    /// Ask for `shot` in place of any request that is not started yet.
    pub fn request(&self, shot: Shot) {
        if let Ok(mut mail) = self.shared.mail.lock() {
            mail.wanted = Some(shot);
            self.shared.newer.store(true, Ordering::Relaxed);
            self.shared.wake.notify_one();
        }
    }

    /// The pixels that a quick picture has time for on this computer: the
    /// last quick pictures say it.
    #[must_use]
    pub fn quick_pixels(&self) -> u32 {
        self.shared.pixels.load(Ordering::Relaxed)
    }

    /// The newest picture since the last take. A lost thread is an error.
    pub fn take(&self) -> Option<Result<Picture, String>> {
        let lost = || Err("the picture thread stopped".to_owned());
        let Ok(mut mail) = self.shared.mail.lock() else { return Some(lost()) };
        mail.done.take().or_else(|| self.worker.as_ref().is_some_and(JoinHandle::is_finished).then(lost))
    }
}

impl Drop for Tracer {
    fn drop(&mut self) {
        if let Ok(mut mail) = self.shared.mail.lock() {
            mail.stop = true;
        }
        self.shared.newer.store(true, Ordering::Relaxed);
        self.shared.wake.notify_all();
    }
}

fn next(shared: &Shared) -> Option<Shot> {
    let mut mail = shared.mail.lock().ok()?;
    loop {
        if mail.stop {
            return None;
        }
        if let Some(shot) = mail.wanted.take() {
            shared.newer.store(false, Ordering::Relaxed);
            return Some(shot);
        }
        mail = shared.wake.wait(mail).ok()?;
    }
}

fn run(shared: &Shared) {
    let (mut columns, never) = (None, AtomicBool::new(false));
    while let Some(shot) = next(shared) {
        let start = Instant::now();
        let traced = catch_unwind(AssertUnwindSafe(|| trace_until(&shot, if shot.quick { &never } else { &shared.newer }, &mut columns)));
        let traced = traced.unwrap_or_else(|_| Err("the picture stopped with an internal error".to_owned()));
        if shot.quick && traced.is_ok() {
            let now = shared.pixels.load(Ordering::Relaxed);
            shared.pixels.store(allowed(now, shot.w.saturating_mul(shot.h), start.elapsed().as_secs_f32()), Ordering::Relaxed);
        }
        // A picture that a newer request stopped is not one to show.
        let Some(traced) = traced.transpose() else { continue };
        if let Ok(mut mail) = shared.mail.lock() {
            mail.done = Some(traced);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_of_a_quick_picture_follows_the_time_it_takes() {
        assert_eq!(allowed(100_000, 100_000, QUICK), 100_000, "on time");
        assert_eq!(allowed(100_000, 100_000, 1.2 * QUICK), 100_000, "near enough");
        assert!((49_000..=51_000).contains(&allowed(100_000, 100_000, 2.0 * QUICK)), "too slow");
        assert_eq!(allowed(100_000, 100_000, 0.1 * QUICK), 200_000, "fast: at most two times the size in one step");
        assert_eq!(allowed(100_000, 30_000, 0.1 * QUICK), 100_000, "a small view says nothing of a larger one");
        assert_eq!((allowed(LEAST, LEAST, 9.0), allowed(MOST, MOST, 0.001)), (LEAST, MOST));
    }
}
