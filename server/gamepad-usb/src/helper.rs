//! L'aide root d'une Station Linux : elle tient la manette USB, et la Station,
//! qui n'est pas root, lui parle par un socket local.
//!
//! Brancher un périphérique USB par `vhci_hcd` demande les droits
//! d'administrateur, et donnerait à qui les a n'importe quel périphérique :
//! clé USB, carte réseau. L'aide ne sait donc présenter qu'une DualSense ; la
//! Station ne lui donne que des rapports de manette, et en reçoit ce que les
//! jeux lui envoient. Connexion fermée, manette débranchée.
//!
//! Messages : taille (2 octets, petit bout d'abord), sorte, contenu.

use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};
use std::time::Duration;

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

/// Tient une manette pour la Station, jusqu'à ce qu'elle raccroche. `attach`
/// donne au noyau l'autre bout du tuyau.
pub fn serve(station: UnixStream, attach: impl FnOnce(OwnedFd) -> io::Result<()>) -> io::Result<()> {
    // Une connexion muette, ou une Station figée, ne garde pas l'aide.
    station.set_read_timeout(Some(Duration::from_secs(5)))?;
    station.set_write_timeout(Some(Duration::from_secs(2)))?;
    let (mut from, to) = (station.try_clone()?, Arc::new(Mutex::new(station.try_clone()?)));
    let hello = match read(&mut from, 1024)? {
        (HELLO, body) => features(&body),
        _ => None,
    };
    let Some(features) = hello else {
        return write(&mut *to.lock().unwrap(), FAILED, "demande inconnue".as_bytes());
    };
    let (ours, kernel) = UnixStream::pair()?;
    let pad = Pad::new(Box::new(ours.try_clone()?), features);
    let usb = {
        let (pad, pipe, to, station) = (pad.clone(), ours.try_clone()?, to.clone(), station.try_clone()?);
        std::thread::spawn(move || {
            let ended = pad.run(pipe, &mut |from| {
                let mut to = to.lock().unwrap();
                let sent = match from {
                    FromHost::Output(report) => write(&mut *to, OUTPUT, &report[..report.len().min(64)]),
                    // Un envoi de l'ordinateur peut dépasser un message.
                    FromHost::Sound(pcm) => pcm.chunks(32 << 10).try_for_each(|part| write(&mut *to, SOUND, part)),
                    FromHost::SoundClosed => write(&mut *to, SOUND_CLOSED, &[]),
                };
                if sent.is_err() {
                    let _ = station.shutdown(Shutdown::Both);
                }
            });
            // Le noyau a débranché la manette : la Station l'apprend.
            let _ = station.shutdown(Shutdown::Both);
            ended
        })
    };
    let attached = attach(kernel.into());
    // Le verrou se rend avant la boucle : l'autre fil écrit aussi à la Station.
    let told = match &attached {
        Ok(()) => write(&mut *to.lock().unwrap(), READY, &[]),
        Err(e) => write(&mut *to.lock().unwrap(), FAILED, e.to_string().as_bytes()),
    };
    let result = match attached {
        Err(_) => told,
        Ok(()) => told.and_then(|()| {
            station.set_read_timeout(None)?;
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
        }),
    };
    let _ = ours.shutdown(Shutdown::Both);
    let _ = usb.join();
    result
}

/// Le contrôleur USB virtuel de Linux (module `vhci_hcd`, dans le noyau de
/// toutes les distributions).
const VHCI: &str = "/sys/devices/platform/vhci_hcd.0";
/// `USB_SPEED_HIGH`, celle d'une DualSense.
const HIGH_SPEED: u32 = 3;

/// Les ports libres du contrôleur à la vitesse de la manette, d'après son
/// fichier `status` (`hub port sta spd dev sockfd local_busid` ; 4 : libre).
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

#[cfg(test)]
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
