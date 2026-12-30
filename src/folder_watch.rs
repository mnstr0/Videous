// SPDX-License-Identifier: GPL-3.0-or-later

//! Has the system report changes in folders ("inotify"), so nobody has to keep looking.
//!
//! It also reports when disks are mounted or unmounted. What it can't report are changes that
//! another computer makes on a network drive.

use std::collections::{HashMap, HashSet};
use std::ffi::CString;
use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};

/// Something was added, removed or renamed, or the folder itself was. Writing into a file that
/// is there already doesn't count.
const CHANGES: u32 = libc::IN_CREATE
	| libc::IN_DELETE
	| libc::IN_MOVED_FROM
	| libc::IN_MOVED_TO
	| libc::IN_DELETE_SELF
	| libc::IN_MOVE_SELF
	| libc::IN_ATTRIB
	| libc::IN_ONLYDIR;

/// The kinds of disks that other computers may change, by their numbers in Linux: NFS, the
/// three of SMB, FUSE (such as sshfs), 9P, Ceph and AFS.
const REMOTE: [u32; 8] = [
	0x6969,
	0x517B,
	0xFF53_4D42,
	0xFE53_4D42,
	0x6573_5546,
	0x0102_1997,
	0x00C3_6400,
	0x5346_414F,
];

#[derive(Debug, Clone, PartialEq)]
pub enum Change {
	/// In this folder, or the folder itself.
	Folder(String),
	/// Anything may have changed: a disk came or went, or there were too many changes to list.
	Anything,
}

#[derive(Clone)]
pub struct FolderWatch(Arc<Shared>);

struct Shared {
	inotify: OwnedFd,
	watches: Mutex<Watches>,
}

#[derive(Default)]
struct Watches {
	/// The folders that each of the system's watches is for.
	folders: HashMap<i32, HashSet<String>>,
	/// The watch of each folder.
	numbers: HashMap<String, i32>,
}

impl Shared {
	fn watches(&self) -> MutexGuard<'_, Watches> {
		self.watches.lock().unwrap_or_else(PoisonError::into_inner)
	}
}

impl FolderWatch {
	/// Starts a thread that sleeps until the system reports something.
	pub fn new() -> io::Result<(Self, UnboundedReceiver<Change>)> {
		// SAFETY: it takes no pointers.
		let inotify = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
		if inotify < 0 {
			return Err(io::Error::last_os_error());
		}
		let shared = Arc::new(Shared {
			// SAFETY: it was just opened, and nothing else has it.
			inotify: unsafe { OwnedFd::from_raw_fd(inotify) },
			watches: Mutex::default(),
		});
		let mounts = File::open("/proc/self/mountinfo")?;
		let (sender, receiver) = unbounded();
		let listening = shared.clone();
		std::thread::Builder::new()
			.name("folder watch".to_owned())
			.spawn(move || listen(&listening, &mounts, &sender))?;
		Ok((Self(shared), receiver))
	}

	/// Starts to report changes in a folder. If it is missing, the closest folder above it is
	/// watched instead, to notice when it comes back. Returns whether every change will be
	/// reported. May have to wait for the disk.
	pub fn watch(&self, folder: &str) -> bool {
		let Some(place) = Path::new(folder).ancestors().find(|place| place.is_dir()) else {
			return false;
		};
		let Ok(path) = CString::new(place.as_os_str().as_encoded_bytes()) else {
			return false;
		};
		// SAFETY: the path ends with a zero and lives until the call is over.
		let watch =
			unsafe { libc::inotify_add_watch(self.0.inotify.as_raw_fd(), path.as_ptr(), CHANGES) };
		if watch < 0 {
			log::warn!("cannot watch {folder}: {}", io::Error::last_os_error());
			return false;
		}
		let mut watches = self.0.watches();
		watches
			.folders
			.entry(watch)
			.or_default()
			.insert(folder.to_owned());
		let before = watches.numbers.insert(folder.to_owned(), watch);
		if let Some(before) = before.filter(|before| *before != watch) {
			self.forget(&mut watches, before, folder);
		}
		drop(watches);
		!is_remote(&path)
	}

	/// Stops watching all other folders. The list must be sorted.
	pub fn keep_only(&self, folders: &[String]) {
		let mut watches = self.0.watches();
		let gone = watches
			.numbers
			.extract_if(|folder, _| folders.binary_search(folder).is_err())
			.collect::<Vec<_>>();
		for (folder, watch) in gone {
			self.forget(&mut watches, watch, &folder);
		}
	}

	/// Ends a watch once no folder needs it.
	fn forget(&self, watches: &mut Watches, watch: i32, folder: &str) {
		let Some(folders) = watches.folders.get_mut(&watch) else {
			return;
		};
		folders.remove(folder);
		if folders.is_empty() {
			watches.folders.remove(&watch);
			// SAFETY: it takes no pointers. The watch may be gone already, which is fine.
			unsafe { libc::inotify_rm_watch(self.0.inotify.as_raw_fd(), watch) };
		}
	}
}

fn is_remote(path: &CString) -> bool {
	// SAFETY: zeros are valid for this plain C struct.
	let mut facts: libc::statfs = unsafe { std::mem::zeroed() };
	// SAFETY: the path ends with a zero, and both live until the call is over.
	let result = unsafe { libc::statfs(path.as_ptr(), &raw mut facts) };
	// The numbers have 32 bits, whatever the type of the field.
	result != 0 || REMOTE.contains(&(facts.f_type as u32))
}

fn listen(shared: &Shared, mounts: &File, sender: &UnboundedSender<Change>) {
	let wait_for = |fd: i32, events| libc::pollfd {
		fd,
		events,
		revents: 0,
	};
	loop {
		let mut sources = [
			wait_for(shared.inotify.as_raw_fd(), libc::POLLIN),
			// This is how the system says that the list of disks has changed.
			wait_for(mounts.as_raw_fd(), libc::POLLPRI),
		];
		// SAFETY: the pointer and length are those of the array.
		let result = unsafe { libc::poll(sources.as_mut_ptr(), 2, -1) };
		if result < 0 {
			let error = io::Error::last_os_error();
			if error.kind() == io::ErrorKind::Interrupted {
				continue;
			}
			log::error!("changes in the library are no longer noticed: {error}");
			return;
		}
		let mut changes = HashSet::new();
		let mut anything = sources[1].revents != 0;
		if sources[0].revents != 0 {
			for (watch, kind) in read_events(&shared.inotify) {
				if kind & libc::IN_Q_OVERFLOW != 0 {
					anything = true;
				}
				let mut watches = shared.watches();
				// The system has ended this watch, because the folder is gone.
				let folders = if kind & libc::IN_IGNORED != 0 {
					watches.folders.remove(&watch)
				} else {
					watches.folders.get(&watch).cloned()
				};
				changes.extend(folders.into_iter().flatten());
			}
		}
		let changes = changes.into_iter().map(Change::Folder);
		for change in changes.chain(anything.then_some(Change::Anything)) {
			if sender.unbounded_send(change).is_err() {
				return;
			}
		}
	}
}

/// What has been reported: the watch and the kind of each change.
fn read_events(inotify: &OwnedFd) -> Vec<(i32, u32)> {
	const HEAD: usize = size_of::<libc::inotify_event>();
	let mut buffer = [0_u8; 16 * 1024];
	// SAFETY: the pointer and length are those of the buffer.
	let length = unsafe {
		libc::read(
			inotify.as_raw_fd(),
			buffer.as_mut_ptr().cast(),
			buffer.len(),
		)
	};
	let mut rest = &buffer[..usize::try_from(length).unwrap_or(0)];
	let mut events = Vec::new();
	while rest.len() >= HEAD {
		// SAFETY: there are enough bytes, and any bytes make a valid event.
		let event: libc::inotify_event = unsafe { std::ptr::read_unaligned(rest.as_ptr().cast()) };
		events.push((event.wd, event.mask));
		// The name of the file follows.
		rest = rest.get(HEAD + event.len as usize..).unwrap_or_default();
	}
	events
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::store::TestFolder;
	use std::time::{Duration, Instant};

	/// Waits until this folder is reported.
	fn reported(changes: &mut UnboundedReceiver<Change>, folder: &str) -> bool {
		let start = Instant::now();
		while start.elapsed() < Duration::from_secs(2) {
			match changes.try_recv() {
				Ok(change) if change == Change::Folder(folder.to_owned()) => return true,
				Ok(_) => {}
				Err(_) => std::thread::sleep(Duration::from_millis(5)),
			}
		}
		false
	}

	/// Whether nothing at all is reported about a folder for a moment.
	fn silent(changes: &mut UnboundedReceiver<Change>) -> bool {
		std::thread::sleep(Duration::from_millis(50));
		while let Ok(change) = changes.try_recv() {
			if change != Change::Anything {
				return false;
			}
		}
		true
	}

	#[test]
	fn reports_what_happens_in_a_folder() {
		let test = TestFolder::new("watch");
		let path = |name: &str| format!("{}/{name}", test.0.display());
		let films = path("films");
		std::fs::create_dir(&films).expect("the test folder is writable");
		let (watch, mut changes) = FolderWatch::new().expect("the system has inotify");
		watch.watch(&films);
		assert!(silent(&mut changes));

		std::fs::write(path("films/a"), "").expect("it is writable");
		assert!(reported(&mut changes, &films), "a new file");
		assert!(silent(&mut changes));
		std::fs::write(path("films/a"), "more").expect("it is writable");
		assert!(silent(&mut changes), "only the contents of a file changed");
		std::fs::rename(path("films/a"), path("films/b")).expect("it is there");
		assert!(reported(&mut changes, &films), "a new name");
		std::fs::remove_dir_all(&films).expect("it is there");
		assert!(reported(&mut changes, &films), "the folder is gone");

		// Now it is missing, even with the folder above it.
		let inner = path("films/new");
		watch.watch(&inner);
		silent(&mut changes);
		std::fs::create_dir(&films).expect("the test folder is writable");
		assert!(reported(&mut changes, &inner), "it may be back");

		watch.watch(&films);
		watch.keep_only(&[]);
		silent(&mut changes);
		std::fs::write(path("films/c"), "").expect("it is writable");
		assert!(silent(&mut changes), "it isn't watched any more");
	}
}
