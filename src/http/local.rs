//! OS-local, LF-delimited IPC. Never remove an existing path at startup.
use std::{io, path::Path};

#[cfg(unix)]
mod os {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt},
        path::PathBuf,
    };
    use tokio::net::UnixListener;
    pub type Stream = tokio::net::UnixStream;

    pub struct Listener {
        socket: UnixListener,
        path: PathBuf,
        identity: (u64, u64),
    }

    impl Listener {
        pub fn bind(path: &Path) -> io::Result<Self> {
            let socket = UnixListener::bind(path)?;
            let info = fs::symlink_metadata(path)?;
            let listener = Self {
                socket,
                path: path.into(),
                identity: (info.dev(), info.ino()),
            };
            fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
            Ok(listener)
        }

        pub async fn accept(&mut self) -> io::Result<Stream> {
            Ok(self.socket.accept().await?.0)
        }
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            if let Ok(info) = fs::symlink_metadata(&self.path)
                && info.file_type().is_socket()
                && (info.dev(), info.ino()) == self.identity
            {
                let _ = fs::remove_file(&self.path);
            }
        }
    }
}

#[cfg(windows)]
mod os {
    use super::*;
    use std::path::PathBuf;
    use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
    pub type Stream = NamedPipeServer;

    pub struct Listener {
        pipe: NamedPipeServer,
        path: PathBuf,
    }

    fn create(path: &Path, first: bool) -> io::Result<NamedPipeServer> {
        ServerOptions::new()
            .first_pipe_instance(first)
            .reject_remote_clients(true)
            .create(path)
    }

    impl Listener {
        pub fn bind(path: &Path) -> io::Result<Self> {
            Ok(Self {
                pipe: create(path, true)?,
                path: path.into(),
            })
        }

        pub async fn accept(&mut self) -> io::Result<Stream> {
            self.pipe.connect().await?;
            let next = create(&self.path, false)?;
            Ok(std::mem::replace(&mut self.pipe, next))
        }
    }
}

pub(super) use os::{Listener, Stream};
