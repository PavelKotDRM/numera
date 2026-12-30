//! Commit a validated snapshot atomically. A second window must reload a
//! changed file before editing, even if the change was made outside Numera.
use crate::{DictionarySet, Error, ErrorCode, UserDictionary, limits, parse_dictionaries, tr};
use std::fs::{File, OpenOptions, create_dir_all};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

fn io_error(e: io::Error) -> Error {
    Error::new(ErrorCode::InvalidFormat, tr().io_error(e))
}

fn read(path: &Path) -> Result<Option<Vec<u8>>, Error> {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io_error(e)),
    };
    let mut bytes = vec![];
    file.take(limits::DICTIONARY_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if bytes.len() > limits::DICTIONARY_BYTES {
        return Err(Error::limit("dictionary_bytes"));
    }
    Ok(Some(bytes))
}

fn encode(list: &[UserDictionary]) -> Result<Vec<u8>, Error> {
    let mut bytes = serde_json::to_vec_pretty(list).expect("only strings, enums and lists");
    bytes.push(b'\n');
    if bytes.len() > limits::DICTIONARY_BYTES {
        return Err(Error::limit("dictionary_bytes"));
    }
    Ok(bytes)
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut next = tempfile::NamedTempFile::new_in(parent(path))?;
    next.write_all(bytes)?;
    next.as_file().sync_all()?;
    next.persist(path).map_err(|e| e.error)?;
    Ok(())
}

#[derive(Default)]
pub(super) struct Library {
    pub(super) list: Vec<UserDictionary>,
    pub(super) active: DictionarySet,
    pub(super) path: Option<PathBuf>,
    pub(super) blocked: Option<String>,
    previous: Option<Vec<u8>>,
}

impl Library {
    pub(super) fn local() -> Self {
        let path = std::env::var_os("NUMERA_DICTIONARIES_FILE")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            // Explicit opt-in for portable workshop installations. A normal
            // upgrade keeps using the user's data directory.
            .or_else(|| {
                let exe = std::env::current_exe().ok()?;
                exe.with_file_name("numera.portable")
                    .is_file()
                    .then(|| exe.with_file_name("dictionaries.json"))
            })
            .or_else(|| eframe::storage_dir("Numera").map(|dir| dir.join("dictionaries.json")));
        match path {
            Some(path) => Self::open(path),
            None => Self {
                blocked: Some(tr().dict_no_file().into()),
                ..Self::default()
            },
        }
    }

    pub(super) fn open(path: PathBuf) -> Self {
        let mut lib = Self {
            path: Some(path),
            ..Self::default()
        };
        if let Err(err) = lib.reload() {
            lib.blocked = Some(tr().dict_read_error(err.message));
        }
        lib
    }

    pub(super) fn reload(&mut self) -> Result<(), Error> {
        let path = self
            .path
            .as_deref()
            .ok_or_else(|| Error::new(ErrorCode::Internal, tr().dict_no_file()))?;
        let bytes = read(path)?;
        let list = bytes
            .as_deref()
            .map(parse_dictionaries)
            .transpose()?
            .unwrap_or_default();
        let active = DictionarySet::compile(&list)?;
        self.previous = bytes;
        self.list = list;
        self.active = active;
        self.blocked = None;
        Ok(())
    }

    pub(super) fn save(&mut self, list: Vec<UserDictionary>) -> Result<(), Error> {
        if let Some(reason) = &self.blocked {
            return Err(Error::new(ErrorCode::Conflict, reason));
        }
        let active = DictionarySet::compile(&list)?;
        let bytes = encode(&list)?;
        if let Some(ref path) = self.path {
            create_dir_all(parent(path)).map_err(io_error)?;
            let lock = OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(path.with_extension("json.lock"))
                .map_err(io_error)?;
            lock.try_lock()
                .map_err(|_| Error::new(ErrorCode::Conflict, tr().dict_external()))?;
            if self.previous != read(path)? {
                return Err(Error::new(ErrorCode::Conflict, tr().dict_external()));
            }
            replace(path, &bytes).map_err(io_error)?;
        }
        self.previous = Some(bytes);
        self.list = list;
        self.active = active;
        Ok(())
    }

    pub(super) fn export(&self, path: &Path, selection: Option<usize>) -> Result<(), Error> {
        if let Some(source) = &self.path
            && (source == path
                || (source.exists() && source.canonicalize().ok() == path.canonicalize().ok()))
        {
            return Err(Error::new(ErrorCode::Conflict, tr().dict_working_file()));
        }
        let list = selection.map_or(self.list.as_slice(), |i| {
            std::slice::from_ref(&self.list[i])
        });
        replace(path, &encode(list)?).map_err(io_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn commits_survive_restart_and_do_not_clobber_other_windows() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("подкаталог").join("车间.json");
        let mut a = Library::open(path.clone());
        let mut b = Library::open(path.clone());
        let list =
            parse_dictionaries(include_bytes!("../../../examples/dictionaries.json")).unwrap();
        a.save(list.clone()).unwrap();
        let data = fs::read(&path).unwrap();
        assert_eq!(parse_dictionaries(&data).unwrap(), list);
        assert!(b.save(Vec::new()).is_err());
        assert_eq!(fs::read(&path).unwrap(), data);
        assert!(b.list.is_empty());
        b.reload().unwrap();
        assert_eq!(list, b.list);
        let mut bad = list.clone();
        bad[0].entries[0].zh.clear();
        assert!(a.save(bad).is_err());
        assert_eq!(a.list, list);
        assert_eq!(fs::read(&path).unwrap(), data);
        let mut updated = b.list.clone();
        updated.push(UserDictionary::new("Испытания"));
        b.save(updated.clone()).unwrap();
        let last = Library::open(path.clone());
        assert_eq!(last.list, updated);
        let exported = root.path().join("export.json");
        last.export(&exported, Some(0)).unwrap();
        assert_eq!(Library::open(exported).list, list);
        assert!(last.export(&path, Some(0)).is_err());
        assert_eq!(Library::open(path).list, updated);
    }

    #[test]
    fn damaged_file_is_preserved_and_can_be_reloaded() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("broken.json");
        fs::write(&path, "{").unwrap();
        let mut lib = Library::open(path.clone());
        assert!(lib.blocked.is_some());
        assert!(lib.save(vec![]).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{");
        fs::write(&path, "[]").unwrap();
        lib.reload().unwrap();
        lib.save(vec![UserDictionary::new("ОК")]).unwrap();
        assert_eq!(Library::open(path).list.len(), 1);
    }
}
