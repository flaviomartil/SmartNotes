//! Notes on disk: one file each, replaced whole so a crash can't leave half a note.
use crate::app::Kit;
use crate::model::{Id, Note};
use crate::theme::Rgba;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::{fs, io};

const VERSION: u8 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Folder {
    pub id: Id,
    pub name: String,
    pub color: Rgba,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum View {
    #[default]
    Grid,
    List,
    Blocks,
}

/// Everything the library remembers besides the notes.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Shelf {
    pub folders: Vec<Folder>,
    pub next: Id,
    pub view: View,
    pub by_name: bool,
    pub kit: Kit,
}

pub fn asset(dir: &Path, id: Id) -> PathBuf {
    dir.join(format!("asset-{id}.png"))
}

fn note_file(dir: &Path, id: Id) -> PathBuf {
    dir.join(format!("note-{id}.bin"))
}

fn write<T: Serialize>(path: &Path, what: &T) -> io::Result<()> {
    let mut bytes = vec![VERSION];
    bytes.extend(postcard::to_stdvec(what).map_err(io::Error::other)?);
    let fresh = path.with_extension("new");
    fs::write(&fresh, bytes)?;
    fs::rename(fresh, path)
}

fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = fs::read(path).ok()?;
    match bytes.split_first() {
        Some((&VERSION, rest)) => postcard::from_bytes(rest).ok(),
        _ => None,
    }
}

pub fn load(dir: &Path) -> io::Result<Option<(Shelf, Vec<Note>)>> {
    fs::create_dir_all(dir)?;
    let shelf: Option<Shelf> = read(&dir.join("shelf.bin"));
    let mut notes = Vec::new();
    for e in fs::read_dir(dir)?.flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("note-") && name.ends_with(".bin") {
            match read::<Note>(&path) {
                Some(n) => notes.push(n),
                // Keep what we can't read, out of the way.
                None => fs::rename(&path, path.with_extension("unreadable"))?,
            }
        }
    }
    if shelf.is_none() && notes.is_empty() {
        return Ok(None);
    }
    notes.sort_by_key(|n| n.id);
    let mut shelf = shelf.unwrap_or_default();
    shelf.next = shelf.next.max(notes.last().map_or(0, |n| n.id) + 1);
    Ok(Some((shelf, notes)))
}

pub fn save_shelf(dir: &Path, s: &Shelf) -> io::Result<()> {
    write(&dir.join("shelf.bin"), s)
}

pub fn save_note(dir: &Path, n: &Note) -> io::Result<()> {
    write(&note_file(dir, n.id), &n.tidy())
}

/// Deletes a note and its pictures and recordings, keeping any another note uses.
pub fn remove(dir: &Path, n: &Note, others: &[Note]) {
    use crate::model::Body;
    let pictures = |n: &Note| -> Vec<Id> {
        let on = n.items.iter().filter_map(|i| if let Body::Picture(id) = i.body { Some(id) } else { None });
        n.pages.iter().filter_map(|p| p.back).chain(on).collect()
    };
    let kept: Vec<Id> = others.iter().flat_map(pictures).chain(others.iter().flat_map(|o| o.clips.iter().map(|c| c.id))).collect();
    let _ = fs::remove_file(note_file(dir, n.id));
    for id in pictures(n).into_iter().filter(|i| !kept.contains(i)) {
        let _ = fs::remove_file(asset(dir, id));
    }
    for c in n.clips.iter().filter(|c| !kept.contains(&c.id)) {
        let _ = fs::remove_file(dir.join(format!("clip-{}.m4a", c.id)));
    }
}

pub struct Bitmap {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Bitmap {
    /// Half the size, for drawing small.
    pub fn half(&self) -> Bitmap {
        let (w, h) = ((self.w / 2).max(1), (self.h / 2).max(1));
        let at = |x: u32, y: u32, c: u32| self.rgba[((y.min(self.h - 1) * self.w + x.min(self.w - 1)) * 4 + c) as usize] as u32;
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let (a, b) = (x * 2, y * 2);
                rgba.extend((0..4).map(|c| ((at(a, b, c) + at(a + 1, b, c) + at(a, b + 1, c) + at(a + 1, b + 1, c) + 2) / 4) as u8));
            }
        }
        Bitmap { w, h, rgba }
    }
}

pub fn picture(dir: &Path, id: Id) -> Option<Bitmap> {
    let mut d = png::Decoder::new(io::BufReader::new(fs::File::open(asset(dir, id)).ok()?));
    d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut r = d.read_info().ok()?;
    let mut raw = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut raw).ok()?;
    raw.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw,
        png::ColorType::Rgb => raw.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => raw.chunks(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => raw.iter().flat_map(|&p| [p, p, p, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some(Bitmap { w: info.width, h: info.height, rgba })
}

pub fn picture_size(dir: &Path, id: Id) -> Option<(u32, u32)> {
    let r = png::Decoder::new(io::BufReader::new(fs::File::open(asset(dir, id)).ok()?)).read_info().ok()?;
    Some((r.info().width, r.info().height))
}

// ---- dates ----

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Minutes east of UTC. The shell sets SMARTNOTES_TZ.
fn zone() -> i64 {
    std::env::var("SMARTNOTES_TZ").ok().and_then(|s| s.parse().ok()).unwrap_or(0)
}

/// "5:56 PM" today, "Yesterday", or "Dec 3".
pub fn when(t: u64) -> String {
    let local = |t: u64| t as i64 + zone() * 60;
    let (day, today) = (local(t).div_euclid(86400), local(now()).div_euclid(86400));
    match today - day {
        0 => {
            let s = local(t).rem_euclid(86400);
            let (h, m) = (s / 3600, s / 60 % 60);
            format!("{}:{m:02} {}", (h + 11) % 12 + 1, if h < 12 { "AM" } else { "PM" })
        }
        1 => "Yesterday".into(),
        _ => {
            // Howard Hinnant's days-to-date.
            let z = day + 719468;
            let era = z.div_euclid(146097);
            let doe = z.rem_euclid(146097);
            let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
            let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
            let mp = (5 * doy + 2) / 153;
            let d = doy - (153 * mp + 2) / 5 + 1;
            let m = if mp < 10 { mp + 3 } else { mp - 9 };
            let y = yoe + era * 400 + (m <= 2) as i64;
            let name = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][m as usize - 1];
            if today - day < 300 { format!("{name} {d}") } else { format!("{name} {d}, {y}") }
        }
    }
}

pub fn length(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
