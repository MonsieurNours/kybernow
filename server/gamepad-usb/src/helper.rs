//! L'aide qui tient la manette USB pour la Station (kynput) : sous Linux, un
//! service root, au bout d'un socket local ; sous Windows, un programme que
//! kynput lance, au bout de son entrée et de sa sortie ([`hold`]).
//!
//! Brancher un périphérique USB par `vhci_hcd` demande les droits
//! d'administrateur, et donnerait à qui les a n'importe quel périphérique :
//! clé USB, carte réseau. L'aide ne sait donc présenter qu'une DualSense ; la
//! Station ne lui donne que des rapports de manette, et en reçoit ce que les
//! jeux lui envoient. Connexion fermée, manette débranchée.
//!
//! Messages : taille (2 octets, petit bout d'abord), sorte, contenu.

use std::io::{self, Read, Write};
#[cfg(unix)]
use std::{net::Shutdown, os::fd::OwnedFd, os::unix::net::UnixStream, time::Duration};
use std::sync::{Arc, Mutex};

use crate::usbip::{FromHost, INPUT_SIZE, Pad};

/// Station vers aide : version, puis les rapports de fonction (taille, contenu).
pub const HELLO: u8 = 1;
pub const INPUT: u8 = 2;
/// Aide vers Station.
pub const READY: u8 = 0x81;
pub const FAILED: u8 = 0x82;
pub const OUTPUT: u8 = 0x83;
pub const SOUND: u8 = 0x84;
pub const SOUND_CLOSED: u8 = 0x85;
pub const VERSION: u8 = 1;

fn write(to: &mut impl Write, kind: u8, body: &[u8]) -> io::Result<()> {
    let mut m = Vec::with_capacity(3 + body.len());
    m.extend((body.len() as u16).to_le_bytes());
    m.push(kind);
    m.extend_from_slice(body);
    to.write_all(&m)
}

fn read(from: &mut impl Read, most: usize) -> io::Result<(u8, Vec<u8>)> {
    let mut h = [0u8; 3];
    from.read_exact(&mut h)?;
    let size = usize::from(u16::from_le_bytes([h[0], h[1]]));
    if size > most {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut body = vec![0u8; size];
    from.read_exact(&mut body)?;
    Ok((h[2], body))
}

/// Les rapports de fonction d'un `HELLO` ; `None` : une autre version, ou du
/// bruit.
fn features(hello: &[u8]) -> Option<Vec<Vec<u8>>> {
    let (&VERSION, mut rest) = hello.split_first()? else { return None };
    let mut out = vec![];
    while let Some((&size, after)) = rest.split_first() {
        let report = after.get(..usize::from(size))?;
        if report.is_empty() || report.len() > 64 {
            return None;
        }
        out.push(report.to_vec());
        rest = &after[report.len()..];
    }
    Some(out)
}

/// La liaison USB d'une manette : ce que l'ordinateur y écrit, ce que nous lui
/// répondons, et comment la couper.
pub struct Link {
    pub from: Box<dyn Read + Send>,
    pub to: Box<dyn Write + Send>,
    pub cut: Box<dyn Fn() + Send>,
    /// Ce qui tient le branchement ; lâché après la coupure.
    pub held: Box<dyn std::any::Any + Send>,
}

/// Tient une manette pour la Station, jusqu'à ce que `from` se ferme. `plug`
/// branche la manette ; `hang_up` raccroche quand l'ordinateur la débranche ou
/// que la Station n'écoute plus.
pub fn hold(
    mut from: impl Read,
    to: impl Write + Send + 'static,
    hang_up: impl Fn() + Send + 'static,
    plug: impl FnOnce() -> io::Result<Link>,
) -> io::Result<()> {
    let to = Arc::new(Mutex::new(to));
    let say = |kind: u8, body: &[u8]| write(&mut *to.lock().unwrap(), kind, body);
    let hello = match read(&mut from, 1024)? {
        (HELLO, body) => features(&body),
        _ => None,
    };
    let Some(features) = hello else {
        return say(FAILED, "demande inconnue".as_bytes());
    };
    let link = match plug() {
        Ok(link) => link,
        Err(e) => return say(FAILED, e.to_string().as_bytes()),
    };
    let Link { from: usb_from, to: usb_to, cut, held } = link;
    let pad = Pad::new(usb_to, features);
    let usb = {
        let (pad, to) = (pad.clone(), to.clone());
        std::thread::spawn(move || {
            let ended = pad.run(usb_from, &mut |from| {
                let mut to = to.lock().unwrap();
                let sent = match from {
                    FromHost::Output(report) => write(&mut *to, OUTPUT, &report[..report.len().min(64)]),
                    // Un envoi de l'ordinateur peut dépasser un message.
                    FromHost::Sound(pcm) => pcm.chunks(32 << 10).try_for_each(|part| write(&mut *to, SOUND, part)),
                    FromHost::SoundClosed => write(&mut *to, SOUND_CLOSED, &[]),
                };
                if sent.is_err() {
                    hang_up();
                }
            });
            // L'ordinateur a débranché la manette : la Station l'apprend.
            hang_up();
            ended
        })
    };
    let result = say(READY, &[]).and_then(|()| {
        loop {
            match read(&mut from, 256) {
                Ok((INPUT, body)) => match <&[u8; INPUT_SIZE]>::try_from(&body[..]) {
                    Ok(report) => pad.report(report),
                    Err(_) => break Err(io::ErrorKind::InvalidData.into()),
                },
                // Une Station plus récente.
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::InvalidData => break Err(e),
                Err(_) => break Ok(()),
            }
        }
    });
    cut();
    let _ = usb.join();
    drop(held);
    result
}

/// L'aide de Linux : la Station au bout d'un socket local. `attach` donne au
/// noyau l'autre bout du tuyau.
#[cfg(unix)]
pub fn serve(station: UnixStream, attach: impl FnOnce(OwnedFd) -> io::Result<()>) -> io::Result<()> {
    // Une connexion muette, ou une Station figée, ne garde pas l'aide.
    station.set_read_timeout(Some(Duration::from_secs(5)))?;
    station.set_write_timeout(Some(Duration::from_secs(2)))?;
    let (talk, listen, end) = (station.try_clone()?, station.try_clone()?, station.try_clone()?);
    hold(
        listen,
        talk,
        move || {
            let _ = end.shutdown(Shutdown::Both);
        },
        || {
            let (ours, kernel) = UnixStream::pair()?;
            let link = Link { from: Box::new(ours.try_clone()?), to: Box::new(ours.try_clone()?), cut: Box::new(move || drop(ours.shutdown(Shutdown::Both))), held: Box::new(()) };
            attach(kernel.into())?;
            station.set_read_timeout(None)?;
            Ok(link)
        },
    )
}

/// L'aide de Windows : la Station au bout de l'entrée et de la sortie de ce
/// programme, le pilote usbip-win2 au bout d'une connexion locale.
#[cfg(windows)]
pub fn serve() -> io::Result<()> {
    use std::hash::{BuildHasher, RandomState};
    use std::net::Shutdown;
    use std::time::Duration;

    use crate::windows::{Listener, attach};
    hold(
        io::stdin().lock(),
        io::stdout(),
        // L'entrée ne se ferme pas de ce côté : le programme entier s'arrête,
        // et Windows débranche la manette en perdant sa connexion.
        || std::process::exit(0),
        || {
            let listener = Listener::new()?;
            let port = listener.port()?;
            let name = format!("kn-{:016x}", RandomState::new().hash_one((port, std::process::id())));
            let asked = name.clone();
            crate::default_sound::keep();
            let attached = std::thread::spawn(move || attach(port, &asked, ""));
            let mut pipe = listener.accept(Duration::from_secs(5))?;
            crate::usbip::introduce(&mut pipe, &name)?;
            let (from, to) = (pipe.try_clone()?, pipe.try_clone()?);
            // Le branchement ne se termine qu'après les premières réponses de la
            // manette : il est attendu par qui le tient, pas ici.
            Ok(Link {
                from: Box::new(from),
                to: Box::new(to),
                cut: Box::new(move || drop(pipe.shutdown(Shutdown::Both))),
                held: Box::new(attached),
            })
        },
    )
}

/// Le contrôleur USB virtuel de Linux (module `vhci_hcd`, dans le noyau de
/// toutes les distributions).
#[cfg(unix)]
const VHCI: &str = "/sys/devices/platform/vhci_hcd.0";
/// `USB_SPEED_HIGH`, celle d'une DualSense.
#[cfg(unix)]
const HIGH_SPEED: u32 = 3;

/// Les ports libres du contrôleur à la vitesse de la manette, d'après son
/// fichier `status` (`hub port sta spd dev sockfd local_busid` ; 4 : libre).
#[cfg(unix)]
fn free_ports(status: &str) -> Vec<u32> {
    status
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            (words.next()? == "hs").then_some(())?;
            let port = words.next()?.parse().ok()?;
            (words.next()?.parse::<u32>().ok()? == 4).then_some(port)
        })
        .collect()
}

/// Donne le tuyau au noyau : la manette se branche.
#[cfg(unix)]
pub fn attach(pipe: OwnedFd) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    let status = std::fs::read_to_string(format!("{VHCI}/status")).map_err(|e| io::Error::new(e.kind(), format!("vhci_hcd absent ({e})")))?;
    let mut last = io::Error::new(io::ErrorKind::AddrInUse, "plus de port USB virtuel libre");
    for port in free_ports(&status) {
        // Le noyau garde le tuyau pour lui : notre bout peut se fermer.
        let order = format!("{port} {} {} {HIGH_SPEED}", pipe.as_raw_fd(), 0x0001_0002);
        match std::fs::OpenOptions::new().write(true).open(format!("{VHCI}/attach")).and_then(|mut f| f.write_all(order.as_bytes())) {
            Ok(()) => return Ok(()),
            // Pris entre-temps par un autre.
            Err(e) => last = e,
        }
    }
    Err(last)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn ports() {
        let status = "hub port sta spd dev      sockfd local_busid\n\
                      hs  0000 006 003 00010002 000005 3-1\n\
                      hs  0001 004 000 00000000 000000 0-0\n\
                      hs  0002 004 000 00000000 000000 0-0\n\
                      ss  0008 004 000 00000000 000000 0-0\n";
        assert_eq!(free_ports(status), [1, 2]);
        assert!(free_ports("").is_empty());
    }

    fn hello(stream: &mut UnixStream) {
        write(stream, HELLO, &[VERSION, 3, 9, 1, 2]).unwrap();
    }

    #[test]
    fn a_gamepad_for_the_station() {
        let (mut station, helper) = UnixStream::pair().unwrap();
        station.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let (give, take) = std::sync::mpsc::channel();
        let serving = std::thread::spawn(move || serve(helper, move |fd| give.send(fd).map_err(|_| io::ErrorKind::Other.into())));
        hello(&mut station);
        assert_eq!(read(&mut station, 1024).unwrap(), (READY, vec![]));
        let mut kernel = UnixStream::from(take.recv().unwrap());

        // Un rapport de la Station, lu par l'ordinateur.
        let mut report = [0u8; INPUT_SIZE];
        (report[0], report[8]) = (1, 0x28);
        write(&mut station, INPUT, &report).unwrap();
        let ask = |seq: u32, direction: u32, endpoint: u32, length: u32, data: &[u8]| {
            let mut p: Vec<u8> = [1, seq, 1, direction, endpoint, 0, length, 0, 0, 4, 0, 0].iter().flat_map(|v| v.to_be_bytes()).collect();
            p.extend(data);
            p
        };
        kernel.write_all(&ask(1, 1, 4, 64, &[])).unwrap();
        let mut got = [0u8; 48 + 64];
        kernel.read_exact(&mut got).unwrap();
        assert_eq!(got[48..], report);
        // Un rapport de sortie d'un jeu, rendu à la Station.
        kernel.write_all(&ask(2, 0, 3, 4, &[2, 1, 0, 9])).unwrap();
        assert_eq!(read(&mut station, 1024).unwrap(), (OUTPUT, vec![2, 1, 0, 9]));

        // La Station raccroche : le tuyau du noyau se ferme, la manette part.
        drop(station);
        serving.join().unwrap().unwrap();
        let mut rest = vec![];
        kernel.read_to_end(&mut rest).unwrap();
        assert_eq!(rest.len(), 48, "la réponse au rapport de sortie, puis la fin");
    }

    #[test]
    fn the_kernel_unplugs() {
        let (mut station, helper) = UnixStream::pair().unwrap();
        station.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        // L'ordinateur lâche le tuyau aussitôt.
        let serving = std::thread::spawn(move || serve(helper, |_| Ok(())));
        hello(&mut station);
        let mut end = vec![];
        station.read_to_end(&mut end).unwrap();
        serving.join().unwrap().unwrap();
    }

    #[test]
    fn refusals() {
        for (bytes, attached) in [(&[VERSION + 1][..], true), (&[VERSION, 200, 1], true), (&[VERSION, 0], true), (&[VERSION], false)] {
            let (mut station, helper) = UnixStream::pair().unwrap();
            let serving = std::thread::spawn(move || serve(helper, move |_| if attached { Ok(()) } else { Err(io::ErrorKind::NotFound.into()) }));
            write(&mut station, HELLO, bytes).unwrap();
            let (kind, why) = read(&mut station, 1024).unwrap();
            assert!(kind == FAILED && !why.is_empty());
            serving.join().unwrap().unwrap();
        }
        // Rien de plus gros qu'un rapport.
        let (mut station, helper) = UnixStream::pair().unwrap();
        let serving = std::thread::spawn(move || serve(helper, |fd| { std::mem::forget(fd); Ok(()) }));
        hello(&mut station);
        assert_eq!(read(&mut station, 1024).unwrap().0, READY);
        write(&mut station, INPUT, &[0; 300]).unwrap();
        assert!(serving.join().unwrap().is_err());
    }
}
