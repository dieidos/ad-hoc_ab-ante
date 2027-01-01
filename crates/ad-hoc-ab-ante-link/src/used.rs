//! Invitations already used: one serves once. In this program's memory, or in a folder.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::agreed::{is_line, CLOCKS, INVITE};
use crate::{clock, hold, Failure, Refused};

/// How far ahead an invitation may end: its fifteen minutes, and two for clocks apart.
const AHEAD: u64 = INVITE + CLOCKS;
/// How long a former floor stays, in seconds: another program may be reading the folder.
const OLD: u64 = 3_600;

/// Where used invitations are kept. One serves once. ⛔ These two functions do not call the link: it waits for them.
pub trait Used: Send + Sync {
    /// All that was kept, one a line. `until`: the hour of the invitation about to be used; one that ended is refused.
    fn read(&self, until: u64) -> Result<String, Failure>;
    /// Looks for this line and keeps it until this hour at least, **in one go**: true when it was not there yet. Two links, or two programs that share a file,
    /// may ask at once, and only one may be told true. ⛔ It must be stored when this returns: the answer leaves right after.
    /// ⛔ It does not call the link it serves, not even to ask its state: the link waits for this answer, so both would wait for ever.
    fn add(&self, line: &str, until: u64) -> Result<bool, Failure>;
}

impl<T: Used + ?Sized> Used for Arc<T> {
    fn read(&self, until: u64) -> Result<String, Failure> {
        (**self).read(until)
    }
    fn add(&self, line: &str, until: u64) -> Result<bool, Failure> {
        (**self).add(line, until)
    }
}

/// Refuses an invitation that ended, by the clock or by the floor. **The floor** is the latest end among the lines erased: a clock set back does not bring an
/// invitation to life again. Too far ahead, it says that the clock was wrong before, or is now.
fn in_time(until: u64, floor: u64) -> Result<(), Refused> {
    let now = clock();
    if floor > now + AHEAD {
        return Err(Refused::new("ClockWentBack"));
    }
    if until <= floor.max(now) {
        return Err(Refused::new("InvitationEnded"));
    }
    Ok(())
}

/// A line: 64 hexadecimal digits, and nothing else, since it may become the name of a file.
fn named(line: &str) -> Result<(), Refused> {
    if is_line(line) {
        Ok(())
    } else {
        Err(Refused::new("Malformed"))
    }
}

/// A store in this program's memory. One is used unless you give another, and it forgets with the program.
#[derive(Debug, Default)]
pub struct UsedHere(Mutex<(BTreeMap<String, u64>, u64)>);

impl UsedHere {
    /// An empty one.
    pub const fn new() -> UsedHere {
        UsedHere(Mutex::new((BTreeMap::new(), 0)))
    }

    /// Erases the lines whose hour has come.
    pub fn sweep(&self) {
        let mut all = hold(&self.0);
        let (now, mut floor) = (clock(), all.1);
        all.0.retain(|_, until| {
            if *until <= now {
                floor = floor.max(*until);
            }
            *until > now
        });
        all.1 = floor;
    }

    /// After `ClockWentBack`, **once a person has checked the hour of this device**. Nothing already erased serves again, so an invitation must be new: one of
    /// fifteen minutes, made two minutes from now.
    pub fn clock_checked(&self) {
        hold(&self.0).1 = clock() + AHEAD;
    }
}

impl Used for UsedHere {
    fn read(&self, until: u64) -> Result<String, Failure> {
        let all = hold(&self.0);
        in_time(until, all.1)?;
        Ok(all.0.keys().cloned().collect::<Vec<_>>().join("\n"))
    }

    fn add(&self, line: &str, until: u64) -> Result<bool, Failure> {
        named(line)?;
        self.sweep();
        let mut all = hold(&self.0);
        in_time(until, all.1)?;
        if all.0.contains_key(line) {
            return Ok(false);
        }
        all.0.insert(line.to_string(), until);
        Ok(true)
    }
}

/// A store in a folder: `Given::new(send).used(UsedFolder::new("…/used")?)`.
///
/// No lock, so nothing stays locked when a program dies: one file for each invitation, which the system lets only one program create. The folder is on this
/// device's own disk: neither a network, nor a folder kept the same elsewhere, nor a copy put back. Programs in Node and in Python may share it.
#[derive(Debug, Clone)]
pub struct UsedFolder(PathBuf);

/// Gone already, or held by another program, which Windows refuses: the next time erases it.
fn erase(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e)
            if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::PermissionDenied)
                || (cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33))) =>
        {
            Ok(())
        }
        done => done,
    }
}

/// 1 to 16 digits.
fn digits(text: &str) -> Option<u64> {
    let fits = (1..=16).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit());
    fits.then(|| text.parse().ok()).flatten()
}

impl UsedFolder {
    /// This folder, made if needed.
    pub fn new(folder: impl Into<PathBuf>) -> io::Result<UsedFolder> {
        let folder = folder.into();
        let mut make = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut make, 0o700);
        make.recursive(true).create(&folder)?;
        let used = UsedFolder(folder);
        used.sweep()?;
        Ok(used)
    }

    /// Creates a file, or says that it was there. Once it returns, it is on the disk; on Windows, a power cut was not tried.
    fn create(&self, name: &str, text: &str) -> io::Result<bool> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = match options.open(self.0.join(name)) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => return Ok(false),
            file => file?,
        };
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        #[cfg(unix)]
        fs::File::open(&self.0)?.sync_all()?;
        Ok(true)
    }

    fn names(&self) -> io::Result<Vec<String>> {
        let all = fs::read_dir(&self.0)?;
        all.map(|one| Ok(one?.file_name().into_string().unwrap_or_default()))
            .collect()
    }

    fn lines(&self) -> io::Result<Vec<String>> {
        let mut names = self.names()?;
        names.retain(|name| is_line(name));
        Ok(names)
    }

    fn floors(&self) -> io::Result<Vec<u64>> {
        let names = self.names()?;
        let floor = |name: &String| name.strip_prefix("floor-").and_then(digits);
        Ok(names.iter().filter_map(floor).collect())
    }

    fn in_time(&self, until: u64) -> Result<(), Failure> {
        let floor = self.floors()?.into_iter().max().unwrap_or(0);
        Ok(in_time(until, floor)?)
    }

    /// Erases the lines whose hour has come. An empty or unreadable one stays, and refuses.
    pub fn sweep(&self) -> io::Result<()> {
        let now = clock();
        let ends = |name: String| {
            let path = self.0.join(name);
            let until = fs::read_to_string(&path).ok().as_deref().and_then(digits)?;
            (until <= now).then_some((path, until))
        };
        let over: Vec<_> = self.lines()?.into_iter().filter_map(ends).collect();
        let Some(last) = over.iter().map(|(_, until)| *until).max() else {
            return Ok(());
        };
        let top = self.floors()?.into_iter().fold(last, u64::max);
        self.create(&format!("floor-{top}"), "")?;
        for (path, _) in over {
            erase(&path)?;
        }
        self.erase_floors(|floor| floor < top.saturating_sub(OLD))
    }

    fn erase_floors(&self, which: impl Fn(u64) -> bool) -> io::Result<()> {
        for floor in self.floors()?.into_iter().filter(|floor| which(*floor)) {
            erase(&self.0.join(format!("floor-{floor}")))?;
        }
        Ok(())
    }

    /// After `ClockWentBack`, **once a person has checked the hour of this device**. Nothing already erased serves again, so an invitation must be new: one of
    /// fifteen minutes, made two minutes from now.
    pub fn clock_checked(&self) -> io::Result<()> {
        let top = clock() + AHEAD;
        self.create(&format!("floor-{top}"), "")?;
        self.erase_floors(|floor| floor > top)
    }

    /// `beside` runs between the two looks: nothing, but in the trial of what another program may do there.
    fn add_beside(&self, line: &str, until: u64, beside: impl Fn()) -> Result<bool, Failure> {
        named(line)?;
        self.in_time(until)?;
        beside();
        if !self.create(line, &until.to_string())? {
            return Ok(false);
        }
        // Another program may have erased this very line just before: its floor was written first, so it is seen now.
        self.in_time(until)?;
        self.sweep()?;
        Ok(true)
    }
}

impl Used for UsedFolder {
    fn read(&self, until: u64) -> Result<String, Failure> {
        self.in_time(until)?;
        Ok(self.lines()?.join("\n"))
    }

    fn add(&self, line: &str, until: u64) -> Result<bool, Failure> {
        self.add_beside(line, until, || ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SHIFT;

    const LINE: &str = "abababababababababababababababababababababababababababababababab";
    const OTHER: &str = "cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd";

    /// Moves the clock of this thread, which then says this hour.
    fn hour(at: u64) {
        SHIFT.set(0);
        SHIFT.set(at as i64 - clock() as i64);
    }

    struct Folder(UsedFolder);
    impl Folder {
        fn new() -> Folder {
            let name = crate::hex(&*crate::random::<8>().unwrap());
            let at = std::env::temp_dir().join(format!("ab-ante-used-{name}"));
            Folder(UsedFolder::new(at).unwrap())
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0 .0);
        }
    }

    fn why<T: std::fmt::Debug>(given: Result<T, Failure>) -> String {
        given.unwrap_err().to_string()
    }

    type Act<'a> = &'a dyn Fn();

    /// The same trials, for any store.
    fn stores(run: impl Fn(&dyn Used, Act, Act)) {
        let here = UsedHere::new();
        run(&here, &|| here.sweep(), &|| here.clock_checked());
        let held = Folder::new();
        let folder = &held.0;
        run(folder, &|| folder.sweep().unwrap(), &|| {
            folder.clock_checked().unwrap()
        });
    }

    #[test]
    fn once_whatever_the_clock_does() {
        stores(|used, sweep, _| {
            hour(1_000_000);
            assert!(used.add(LINE, 1_000_900).unwrap());
            assert!(!used.add(LINE, 1_000_900).unwrap());
            assert_eq!(used.read(1_000_900).unwrap(), LINE);
            for until in [1_000_000, 999_999] {
                assert_eq!(why(used.add(OTHER, until)), "InvitationEnded");
                assert_eq!(why(used.read(until)), "InvitationEnded");
            }
            for wrong in ["../x", "", &LINE.to_uppercase(), &format!("{LINE}\n")] {
                assert_eq!(why(used.add(wrong, 1_000_900)), "Malformed");
            }
            hour(1_000_900);
            sweep();
            hour(1_000_100);
            assert_eq!(used.read(1_000_901).unwrap(), "");
            assert_eq!(why(used.add(LINE, 1_000_900)), "InvitationEnded");
            assert!(used.add(OTHER, 1_000_901).unwrap());
        });
    }

    #[test]
    fn a_clock_a_year_ahead_then_set_right() {
        const YEAR: u64 = 31_536_000;
        stores(|used, sweep, checked| {
            hour(1_000_000);
            used.add(LINE, 1_000_900).unwrap();
            hour(1_000_000 + YEAR);
            used.add(OTHER, 1_000_900 + YEAR).unwrap();
            hour(1_000_900 + YEAR);
            sweep();
            hour(1_000_100);
            assert_eq!(why(used.add(LINE, 1_001_000)), "ClockWentBack");
            assert_eq!(why(used.read(1_001_000)), "ClockWentBack");
            checked();
            assert_eq!(why(used.add(LINE, 1_000_900)), "InvitationEnded");
            hour(1_000_100 + AHEAD - 899);
            assert!(used.add(LINE, 1_000_100 + AHEAD + 1).unwrap());
        });
    }

    #[test]
    fn another_program_erases_the_line_between_the_two_looks() {
        let held = Folder::new();
        let late = &held.0;
        let first = late.clone();
        hour(1_000_000);
        let given = late.add_beside(LINE, 1_000_010, || {
            assert!(first.add(LINE, 1_000_010).unwrap());
            hour(1_000_010);
            first.sweep().unwrap();
            hour(1_000_000);
        });
        assert_eq!(why(given), "InvitationEnded");
    }

    #[test]
    fn a_folder_keeps_little_and_a_line_that_says_nothing_still_refuses() {
        let held = Folder::new();
        let used = &held.0;
        hour(1_000_000);
        used.add(LINE, 1_000_900).unwrap();
        let path = used.0.join(LINE);
        assert_eq!(fs::read_to_string(&path).unwrap(), "1000900");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |at: &Path| fs::metadata(at).unwrap().permissions().mode() & 0o777;
            assert_eq!((mode(&used.0), mode(&path)), (0o700, 0o600));
        }
        fs::write(used.0.join(OTHER), "").unwrap(); // a program died between two gestures
        hour(1_000_900);
        UsedFolder::new(&used.0).unwrap(); // opening it erases what ended
        let mut names = used.names().unwrap();
        names.sort();
        assert_eq!(names, [OTHER, "floor-1000900"]);
        assert!(!used.add(OTHER, 1_001_000).unwrap());
        hour(1_010_000);
        used.add(LINE, 1_010_100).unwrap();
        hour(1_010_100);
        used.sweep().unwrap();
        assert_eq!(used.floors().unwrap(), [1_010_100]); // the old floor went
    }

    #[test]
    fn of_all_who_ask_at_once_one_alone_uses_the_invitation() {
        SHIFT.set(0);
        let until = clock() + 900;
        stores(|used, _, _| {
            let first = std::thread::scope(|s| {
                let ask = || used.add(LINE, until).unwrap();
                let asked: Vec<_> = (0..8).map(|_| s.spawn(ask)).collect();
                let told = asked.into_iter().map(|one| one.join().unwrap());
                told.filter(|new| *new).count()
            });
            assert_eq!(first, 1);
            assert_eq!(used.read(until).unwrap(), LINE);
        });
    }
}
