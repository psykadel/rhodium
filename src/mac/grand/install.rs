//! One user-initiated download. Verify the pinned archive before extracting it
//! into a private staging directory. Only publish a fully decoded bank.
use super::*;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        mpsc::{self, Receiver},
        Arc,
    },
    thread,
    time::Duration,
};
const URL:&str="https://archive.org/download/httpswww.ir.isas.jaxa.jpcyamauchaccuratesalamander/AccurateSalamanderGrandPianoV6.3_48khz24bit_flac.zip";
const BYTES: u64 = 790483327;
const DIGEST: &str = "5f22c5ab11820782d76bdc96a235d94648cc7db804b6d9bcd1ba8241d24de3d9";
const VERSION: &str = "Accurate-Salamander-6.3";
const ZIP: &str = "Accurate-Salamander-6.3.zip.part";
#[cfg(test)]
pub fn library() -> PathBuf {
    PathBuf::from("target/grand/first-use")
}
#[cfg(not(test))]
pub fn library() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
        .join("Library/Application Support/Rhodium")
}
pub fn installed() -> bool {
    bank::present(&library().join(VERSION))
}
pub enum Update {
    Progress(&'static str, f64),
    Complete(Result<()>),
}
type Tx = mpsc::Sender<Update>;
pub struct Task {
    pub updates: Receiver<Update>,
    cancel: Arc<AtomicBool>,
    handle: thread::JoinHandle<()>,
}
impl Drop for Task {
    fn drop(&mut self) {
        self.cancel.store(true, Release);
        // Give an active transfer time to reap its curl child on normal quit.
        for _ in 0..20 {
            if self.handle.is_finished() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}
impl Task {
    pub fn begin(download: bool) -> Self {
        let (tx, updates) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let handle = thread::spawn(move || {
            let result = install(&library(), download, &tx, &flag).map(|bank| {
                let _ = BANK.set(bank);
            });
            let _ = tx.send(Update::Complete(result));
        });
        Self {
            updates,
            cancel,
            handle,
        }
    }
}
extern "C" {
    fn CC_SHA256_Init(c: *mut u32) -> i32;
    fn CC_SHA256_Update(c: *mut u32, data: *const u8, len: u32) -> i32;
    fn CC_SHA256_Final(out: *mut u8, c: *mut u32) -> i32;
}
fn digest(path: &Path) -> Result<String> {
    let mut f = fs::File::open(path).map_err(|_| "Cannot open the download")?;
    let mut state = [0u32; 26];
    let mut bytes = vec![0u8; 1024 * 1024];
    let mut sum = [0u8; 32];
    unsafe {
        CC_SHA256_Init(state.as_mut_ptr());
        loop {
            let n = f.read(&mut bytes).map_err(|_| "Cannot read download")?;
            if n == 0 {
                break;
            }
            CC_SHA256_Update(state.as_mut_ptr(), bytes.as_ptr(), n as u32);
        }
        CC_SHA256_Final(sum.as_mut_ptr(), state.as_mut_ptr());
    }
    Ok(sum.iter().map(|v| format!("{v:02x}")).collect())
}
fn size(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |m| m.len())
}
fn fetch(zip: &Path, tx: &Tx, cancel: &AtomicBool) -> Result<()> {
    if size(zip) > BYTES {
        fs::remove_file(zip).map_err(|_| "Cannot replace incomplete download")?;
    }
    if size(zip) == BYTES {
        return Ok(());
    }
    const MIRROR:&str="https://ia801908.us.archive.org/0/items/httpswww.ir.isas.jaxa.jpcyamauchaccuratesalamander/AccurateSalamanderGrandPianoV6.3_48khz24bit_flac.zip";
    for url in [MIRROR, URL] {
        let mut child = Command::new("/usr/bin/curl")
            .args([
                "-q",
                "--fail",
                "--silent",
                "--location",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--retry",
                "2",
                "--connect-timeout",
                "20",
                "--speed-time",
                "50",
                "--speed-limit",
                "1024",
                "--max-filesize",
                "790483327",
                "--continue-at",
                "-",
                "--output",
            ])
            .arg(zip)
            .arg(url)
            .spawn()
            .map_err(|_| "Unable to start download")?;
        loop {
            if cancel.load(Acquire) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Download paused".into());
            }
            if let Some(exit) = child.try_wait().map_err(|_| "Download interrupted")? {
                if exit.success() && size(zip) == BYTES {
                    return Ok(());
                }
                if exit.code() == Some(33) {
                    let _ = fs::remove_file(zip);
                }
                break;
            }
            let _ = tx.send(Update::Progress(
                "Downloading",
                size(zip) as f64 / BYTES as f64,
            ));
            thread::sleep(Duration::from_millis(140));
        }
    }
    Err("Download interrupted. Check your connection and free space.".into())
}
fn install(root: &Path, download: bool, tx: &Tx, cancel: &AtomicBool) -> Result<Bank> {
    let dest = root.join(VERSION);
    let load = |dir: &Path| {
        Bank::load(dir, |n| {
            let _ = tx.send(Update::Progress("Loading sounds", n as f64 / 641.));
        })
    };
    if !download {
        return load(&dest);
    }
    fs::create_dir_all(root).map_err(|_| "Cannot create the piano library")?;
    let zip = root.join(ZIP);
    fetch(&zip, tx, cancel)?;
    let _ = tx.send(Update::Progress("Verifying sounds", 1.));
    if digest(&zip)? != DIGEST {
        let _ = fs::remove_file(&zip);
        return Err("Download did not match the original. Try again.".into());
    }
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let staging = root.join(format!(".unpacking-{unique}"));
    fs::create_dir(&staging).map_err(|_| "Cannot create the installation folder")?;
    let _ = tx.send(Update::Progress("Unpacking sounds", 1.));
    let result = (|| {
        if !Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(&zip)
            .arg(&staging)
            .status()
            .is_ok_and(|s| s.success())
        {
            return Err("Could not unpack. Check available disk space.".into());
        }
        let bank = load(&staging)?;
        if cancel.load(Acquire) {
            return Err("Download paused".into());
        }
        let backup = root.join(format!(".previous-{unique}"));
        let replace = dest.exists();
        if replace {
            fs::rename(&dest, &backup).map_err(|_| "Cannot update the piano library")?;
        }
        if fs::rename(&staging, &dest).is_err() {
            if replace {
                let _ = fs::rename(&backup, &dest);
            }
            return Err("Cannot publish the piano library".into());
        }
        let _ = fs::remove_file(zip);
        if replace {
            let _ = fs::remove_dir_all(backup);
        }
        Ok(bank)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(staging);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn damaged_download_is_rejected() {
        let path = Path::new("target/grand-corrupt-fixture");
        fs::write(path, b"abc").unwrap();
        assert_eq!(
            digest(path).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_ne!(digest(path).unwrap(), DIGEST);
        fs::remove_file(path).unwrap();
    }
    #[test]
    #[ignore = "Installer integration with isolated trial folder"]
    fn trial_install() {
        let root = Path::new("target/grand/trial");
        let (tx, _) = mpsc::channel();
        let bank = install(
            root,
            !bank::present(&root.join(VERSION)),
            &tx,
            &AtomicBool::new(false),
        )
        .unwrap();
        println!(
            "Decoded {} samples, {} stereo frames",
            bank.clips.len(),
            bank.clips.iter().map(Vec::len).sum::<usize>()
        );
        assert!(bank
            .clips
            .iter()
            .flatten()
            .all(|p| p[0].is_finite() && p[1].is_finite()));
        let _ = BANK.set(bank);
        let mut g = Grand::new(44100.);
        g.activate(0);
        for n in 21..=108 {
            for v in [
                2, 28, 34, 39, 44, 49, 55, 60, 68, 77, 82, 94, 101, 108, 116, 124,
            ] {
                g.clear();
                g.note(n, v);
                assert_eq!(g.voices.len(), 1);
                let mut peak = 0f32;
                for _ in 0..2205 {
                    let s = g.sample();
                    peak = peak.max(s[0].abs()).max(s[1].abs());
                }
                assert!(peak > 0., "silent note {n} velocity {v}");
            }
        }
        g.clear();
        g.note(60, 1);
        assert!(g.voices.is_empty());
        g.controller(64, 127);
        g.note(60, 100);
        g.note(60, 0);
        assert!(g.voices.iter().any(|v| v.r.kind == Kind::Resonance));
        assert!(g.keys[39].pending);
        g.controller(64, 0);
        assert!(g.voices.iter().any(|v| v.r.kind == Kind::Release));
        g.clear();
        let mut player = Player::new(48000.);
        let mut lr = [0.; 128];
        SELECTED.store(true, Release);
        MIDI.push(0, &[176, 64, 127]);
        for k in 21..=108 {
            MIDI.push(0, &[144, k, 87]);
        }
        let start = std::time::Instant::now();
        for _ in 0..750 {
            player.render(&mut lr);
            assert!(lr.iter().all(|x| x.is_finite() && x.abs() <= 1.));
        }
        println!(
            "One second with 88 sustained notes took {:?}, {} voices",
            start.elapsed(),
            player.sampler.voices.len()
        );
        SELECTED.store(false, Release);
        for _ in 0..12 {
            player.render(&mut lr);
        }
        assert!(player.sampler.voices.is_empty());
        assert!(lr.iter().all(|x| *x == 0.));
    }
}
