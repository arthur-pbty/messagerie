//! Fabrique l'installateur, ici, avec la commande `zstd` :
//! `messagerie-pack programme.exe dossier-de-l-app version installateur.exe`

use std::{
    env,
    io::{self, Write},
    path::Path,
    process::{Command, Stdio},
    thread,
};

use messagerie_setup::wrap;

fn main() -> io::Result<()> {
    let all: Vec<String> = env::args().skip(1).collect();
    let [program, dir, version, to] = &all[..] else {
        return Err(io::Error::other("il faut : programme, dossier, version, installateur"));
    };
    let version = version.parse().map_err(io::Error::other)?;
    wrap(Path::new(program), Path::new(dir), version, Path::new(to), squeeze)
}

fn squeeze(plain: Vec<u8>) -> io::Result<Vec<u8>> {
    let mut zstd = Command::new("zstd")
        .args(["-q", "--ultra", "-22", "--long=26", "-T0", "-c"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut to = zstd.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
    let giving = thread::spawn(move || to.write_all(&plain));
    let done = zstd.wait_with_output()?;
    giving.join().map_err(|_| io::ErrorKind::BrokenPipe)??;
    if done.status.success() { Ok(done.stdout) } else { Err(io::Error::other("zstd a échoué")) }
}
