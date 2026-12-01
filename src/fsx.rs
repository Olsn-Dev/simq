//! The few file operations the app needs, so that the same code can run in
//! the browser.
//!
//! In the desktop app these are the ordinary `std::fs` functions. In the web
//! app there is no file system: the "folder" (the mirror of the GitHub
//! repository and the files waiting to be uploaded) lives in memory instead,
//! and the web layer (`crate::web`) keeps the events in the browser's storage
//! between visits.

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use std::path::Path;

    pub use std::fs::{
        create_dir_all, metadata, read, read_dir, read_to_string, remove_file, rename, write, File,
    };

    pub fn open(path: impl AsRef<Path>) -> std::io::Result<File> {
        File::open(path)
    }

    pub fn create(path: impl AsRef<Path>) -> std::io::Result<File> {
        File::create(path)
    }

    pub fn is_dir(path: impl AsRef<Path>) -> bool {
        path.as_ref().is_dir()
    }

    pub fn is_file(path: impl AsRef<Path>) -> bool {
        path.as_ref().is_file()
    }

    pub fn exists(path: impl AsRef<Path>) -> bool {
        path.as_ref().exists()
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use std::cell::RefCell;
    use std::collections::{BTreeMap, BTreeSet};
    use std::ffi::OsString;
    use std::io::{self, Cursor, ErrorKind, Write};
    use std::path::{Path, PathBuf};

    #[derive(Default)]
    struct Disk {
        files: BTreeMap<PathBuf, Vec<u8>>,
        dirs: BTreeSet<PathBuf>,
    }

    thread_local! {
        static DISK: RefCell<Disk> = RefCell::new(Disk::default());
    }

    fn with<R>(f: impl FnOnce(&mut Disk) -> R) -> R {
        DISK.with(|disk| f(&mut disk.borrow_mut()))
    }

    fn not_found(path: &Path) -> io::Error {
        io::Error::new(ErrorKind::NotFound, format!("{} not found", path.display()))
    }

    pub fn create_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
        let path = path.as_ref();
        with(|disk| {
            for dir in path.ancestors() {
                if dir.as_os_str().is_empty() {
                    break;
                }
                disk.dirs.insert(dir.to_path_buf());
            }
        });
        Ok(())
    }

    pub fn is_dir(path: impl AsRef<Path>) -> bool {
        let path = path.as_ref();
        with(|disk| disk.dirs.contains(path))
    }

    pub fn is_file(path: impl AsRef<Path>) -> bool {
        let path = path.as_ref();
        with(|disk| disk.files.contains_key(path))
    }

    pub fn exists(path: impl AsRef<Path>) -> bool {
        let path = path.as_ref();
        is_dir(path) || is_file(path)
    }

    pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
        let path = path.as_ref();
        with(|disk| disk.files.get(path).cloned()).ok_or_else(|| not_found(path))
    }

    pub fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
        let path = path.as_ref();
        String::from_utf8(read(path)?).map_err(|e| io::Error::new(ErrorKind::InvalidData, e))
    }

    pub fn write(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> io::Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() && !is_dir(parent) {
                return Err(not_found(parent));
            }
        }
        let bytes = bytes.as_ref().to_vec();
        with(|disk| disk.files.insert(path.to_path_buf(), bytes));
        Ok(())
    }

    pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
        let (from, to) = (from.as_ref(), to.as_ref());
        with(|disk| match disk.files.remove(from) {
            Some(bytes) => {
                disk.files.insert(to.to_path_buf(), bytes);
                Ok(())
            }
            None => Err(not_found(from)),
        })
    }

    pub fn remove_file(path: impl AsRef<Path>) -> io::Result<()> {
        let path = path.as_ref();
        with(|disk| disk.files.remove(path))
            .map(|_| ())
            .ok_or_else(|| not_found(path))
    }

    #[allow(clippy::len_without_is_empty)] // like std's Metadata
    pub struct Metadata {
        len: u64,
        file: bool,
    }

    impl Metadata {
        pub fn len(&self) -> u64 {
            self.len
        }
        pub fn is_file(&self) -> bool {
            self.file
        }
        pub fn is_dir(&self) -> bool {
            !self.file
        }
    }

    pub fn metadata(path: impl AsRef<Path>) -> io::Result<Metadata> {
        let path = path.as_ref();
        with(|disk| {
            if let Some(bytes) = disk.files.get(path) {
                Some(Metadata {
                    len: bytes.len() as u64,
                    file: true,
                })
            } else if disk.dirs.contains(path) {
                Some(Metadata {
                    len: 0,
                    file: false,
                })
            } else {
                None
            }
        })
        .ok_or_else(|| not_found(path))
    }

    pub struct FileType {
        dir: bool,
    }

    impl FileType {
        pub fn is_dir(&self) -> bool {
            self.dir
        }
        pub fn is_file(&self) -> bool {
            !self.dir
        }
    }

    pub struct DirEntry {
        path: PathBuf,
        dir: bool,
    }

    impl DirEntry {
        pub fn path(&self) -> PathBuf {
            self.path.clone()
        }
        pub fn file_name(&self) -> OsString {
            self.path
                .file_name()
                .map(OsString::from)
                .unwrap_or_default()
        }
        pub fn file_type(&self) -> io::Result<FileType> {
            Ok(FileType { dir: self.dir })
        }
    }

    /// The direct children of `path`, in name order.
    pub fn read_dir(
        path: impl AsRef<Path>,
    ) -> io::Result<std::vec::IntoIter<io::Result<DirEntry>>> {
        let path = path.as_ref();
        with(|disk| {
            if !disk.dirs.contains(path) {
                return Err(not_found(path));
            }
            let child = |p: &PathBuf| p.parent() == Some(path);
            let mut entries: Vec<io::Result<DirEntry>> = disk
                .dirs
                .iter()
                .filter(|p| child(p))
                .map(|p| {
                    Ok(DirEntry {
                        path: p.clone(),
                        dir: true,
                    })
                })
                .chain(disk.files.keys().filter(|p| child(p)).map(|p| {
                    Ok(DirEntry {
                        path: p.clone(),
                        dir: false,
                    })
                }))
                .collect();
            entries.sort_by_key(|e| e.as_ref().map(|e| e.path.clone()).ok());
            Ok(entries.into_iter())
        })
    }

    pub fn open(path: impl AsRef<Path>) -> io::Result<Cursor<Vec<u8>>> {
        let path = path.as_ref();
        read(path).map(Cursor::new)
    }

    /// A file being written. It appears when it is flushed, synced or dropped.
    pub struct File {
        path: PathBuf,
        bytes: Vec<u8>,
    }

    impl File {
        pub fn sync_all(&mut self) -> io::Result<()> {
            self.flush()
        }
    }

    impl Write for File {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.bytes.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            let bytes = self.bytes.clone();
            with(|disk| disk.files.insert(self.path.clone(), bytes));
            Ok(())
        }
    }

    impl Drop for File {
        fn drop(&mut self) {
            let _ = self.flush();
        }
    }

    pub fn create(path: impl AsRef<Path>) -> io::Result<File> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() && !is_dir(parent) {
                return Err(not_found(parent));
            }
        }
        let file = File {
            path: path.to_path_buf(),
            bytes: Vec::new(),
        };
        with(|disk| disk.files.insert(file.path.clone(), Vec::new()));
        Ok(file)
    }

    /// Every file below `root`, as (path relative to `root`, content).
    pub fn files_under(root: &Path) -> Vec<(String, Vec<u8>)> {
        with(|disk| {
            disk.files
                .iter()
                .filter_map(|(path, bytes)| {
                    let rel = path.strip_prefix(root).ok()?;
                    Some((rel.to_string_lossy().replace('\\', "/"), bytes.clone()))
                })
                .collect()
        })
    }
}

pub use imp::*;
