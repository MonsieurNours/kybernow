//! Essai de la manette USB sous Windows, sans Station ni app :
//!
//! ```text
//! essai_windows present | install <dossier> | remove
//! essai_windows manette            une manette entière : rapports, son, sortie par défaut
//! essai_windows aide               la même par kybernow-gamepad.exe, comme le fera kynput ; puis l'aide tuée
//! essai_windows boucle <n>         n branchements et débranchements
//! essai_windows coupure            la liaison coupée pendant que le son joue
//! essai_windows tenir <secondes>   son et rapports sans arrêt (veille, arrêt de Windows, endurance)
//! ```
//!
//! Le son ne va qu'à la carte de la manette virtuelle : rien ne s'entend.

#[cfg(not(windows))]
fn main() {
    eprintln!("sous Windows seulement");
}

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| args.get(i).and_then(|s| s.parse::<u32>().ok()).unwrap_or(20);
    let done = match args.first().map(String::as_str) {
        Some("present") => kybernow_gamepad_usb::windows::present().map(|p| println!("{p:?}")).map_err(|e| e.to_string()),
        Some("install") => kybernow_gamepad_usb::windows::install(std::path::Path::new(&args[1]), &mut |l| println!("{l}"))
            .map(|r| println!("redémarrage demandé : {r}"))
            .map_err(|e| e.to_string()),
        Some("remove") => kybernow_gamepad_usb::windows::remove(&mut |l| println!("{l}")).map(|r| println!("redémarrage demandé : {r}")).map_err(|e| e.to_string()),
        Some("manette") => essai::whole(),
        Some("boucle") => essai::again(number(1)),
        Some("coupure") => essai::cut(),
        Some("aide") => essai::helper(),
        Some("tenir") => essai::hold(number(1)),
        _ => Err("present | install <dossier> | remove | manette | boucle <n> | coupure | tenir <s>".into()),
    };
    if let Err(e) = done {
        println!("ÉCHEC : {e}");
        std::process::exit(1);
    }
    println!("OK");
}

#[cfg(windows)]
mod essai {
    use std::net::{Shutdown, TcpStream};
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use kybernow_gamepad_usb::usbip::{FromHost, Pad, introduce};
    use kybernow_gamepad_usb::windows::{Attached, Listener, attach};
    use windows::Win32::Devices::HumanInterfaceDevice::*;
    use windows::Win32::Devices::DeviceAndDriverInstallation::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::Media::Audio::Endpoints::*;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::Storage::FileSystem::*;
    use windows::Win32::System::Com::StructuredStorage::{PropVariantClear, PropVariantToStringAlloc};
    use windows::Win32::System::Com::*;
    use windows::core::{GUID, PCWSTR};

    type Done = Result<(), String>;
    fn told<T, E: std::fmt::Display>(what: &str, r: Result<T, E>) -> Result<T, String> {
        r.map_err(|e| format!("{what} : {e}"))
    }

    /// Ce que l'ordinateur a donné à la manette.
    #[derive(Default)]
    struct Got {
        outputs: Mutex<Vec<Vec<u8>>>,
        frames: AtomicU64,
        /// Plus haut de chaque voie.
        peaks: [AtomicU32; 4],
        /// Trous : des blocs arrivés plus de 30 ms après le précédent.
        gaps: AtomicU32,
        longest_us: AtomicU64,
        silent_inside: AtomicU32,
        closed: AtomicU32,
    }

    struct Live {
        pad: Pad,
        got: Arc<Got>,
        pipe: TcpStream,
        attached: Option<Attached>,
    }

    impl Live {
        fn new(n: u32) -> Result<Self, String> {
            let listener = told("écoute", Listener::new())?;
            let port = told("port", listener.port())?;
            let name = format!("kn-{:08x}", std::collections::hash_map::RandomState::new().hash_one((port, n)));
            use std::hash::BuildHasher;
            let asked = name.clone();
            let server = std::thread::spawn(move || -> Result<(Pad, Arc<Got>, TcpStream), String> {
                let mut pipe = told("connexion du pilote", listener.accept(Duration::from_secs(10)))?;
                told("poignée de main", introduce(&mut pipe, &asked))?;
                let pad = Pad::new(Box::new(told("tuyau", pipe.try_clone())?), features());
                let got = Arc::new(Got::default());
                let (p, g, from) = (pad.clone(), got.clone(), told("tuyau", pipe.try_clone())?);
                std::thread::spawn(move || {
                    let mut last: Option<Instant> = None;
                    let r = p.run(from, &mut |f| match f {
                        FromHost::Output(d) => g.outputs.lock().unwrap().push(d.to_vec()),
                        FromHost::SoundClosed => {
                            last = None;
                            g.closed.fetch_add(1, SeqCst);
                        }
                        FromHost::Sound(pcm) => {
                            if let Some(at) = last.replace(Instant::now()) {
                                let us = at.elapsed().as_micros() as u64;
                                g.longest_us.fetch_max(us, SeqCst);
                                if us > 30_000 {
                                    g.gaps.fetch_add(1, SeqCst);
                                }
                            }
                            g.frames.fetch_add(pcm.len() as u64 / 8, SeqCst);
                            let mut any = false;
                            for f in pcm.chunks_exact(8) {
                                for (c, peak) in g.peaks.iter().enumerate() {
                                    let v = i16::from_le_bytes([f[2 * c], f[2 * c + 1]]).unsigned_abs();
                                    any |= v > 0;
                                    peak.fetch_max(v.into(), SeqCst);
                                }
                            }
                            if !any {
                                g.silent_inside.fetch_add(1, SeqCst);
                            }
                        }
                    });
                    if let Err(e) = r {
                        println!("  liaison USB finie : {e}");
                    }
                });
                Ok((pad, got, pipe))
            });
            let attached = told("branchement", attach(port, &name, &format!("KYBERNOW{n:02}")));
            let (pad, got, pipe) = server.join().map_err(|_| "fil du serveur".to_string())??;
            pad.report(&rest(0));
            Ok(Live { pad, got, pipe, attached: Some(attached?) })
        }
    }

    impl Drop for Live {
        fn drop(&mut self) {
            drop(self.attached.take());
            let _ = self.pipe.shutdown(Shutdown::Both);
        }
    }

    fn features() -> Vec<Vec<u8>> {
        // Calibrage neutre, adresse locale, micrologiciel récent : ceux de la Station.
        let mut calibration = vec![0u8; 41];
        calibration[0] = 5;
        let mut pairing = vec![0u8; 20];
        pairing[..7].copy_from_slice(&[9, 1, 2, 3, 4, 5, 2]);
        let mut firmware = vec![0u8; 64];
        firmware[0] = 0x20;
        vec![calibration, pairing, firmware]
    }

    fn rest(seq: u8) -> [u8; 64] {
        let mut r = [0u8; 64];
        r[0] = 1;
        r[1..5].fill(0x80);
        r[7] = seq;
        r[8] = 8;
        (r[33], r[37], r[53], r[54]) = (0x80, 0x80, 0x2a, 0x0c);
        r
    }

    fn until<T>(patience: Duration, mut look: impl FnMut() -> Option<T>) -> Option<(T, Duration)> {
        let begin = Instant::now();
        loop {
            if let Some(v) = look() {
                return Some((v, begin.elapsed()));
            }
            if begin.elapsed() > patience {
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    // --- HID

    struct Hid(HANDLE);
    impl Drop for Hid {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
    unsafe impl Send for Hid {}

    fn hid() -> Option<Hid> {
        unsafe {
            let class = HidD_GetHidGuid();
            let mut size = 0u32;
            if CM_Get_Device_Interface_List_SizeW(&mut size, &class, PCWSTR::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
                return None;
            }
            let mut list = vec![0u16; size as usize];
            if CM_Get_Device_Interface_ListW(&class, PCWSTR::null(), &mut list, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
                return None;
            }
            let path = list.split(|c| *c == 0).find(|p| String::from_utf16_lossy(p).to_ascii_lowercase().contains("vid_054c&pid_0ce6"))?;
            let path: Vec<u16> = path.iter().copied().chain([0]).collect();
            CreateFileW(PCWSTR(path.as_ptr()), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None)
                .ok()
                .map(Hid)
        }
    }

    // --- Son

    const NAME: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };

    fn name_of(d: &IMMDevice) -> String {
        unsafe {
            let Ok(store) = d.OpenPropertyStore(STGM_READ) else { return String::new() };
            let Ok(mut v) = store.GetValue(&NAME) else { return String::new() };
            let text = PropVariantToStringAlloc(&v).ok();
            let _ = PropVariantClear(&mut v);
            text.and_then(|t| {
                let s = t.to_string().ok();
                CoTaskMemFree(Some(t.0 as *const _));
                s
            })
            .unwrap_or_default()
        }
    }

    fn enumerator() -> Result<IMMDeviceEnumerator, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            told("son de Windows", CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL))
        }
    }

    fn card(flow: EDataFlow) -> Option<IMMDevice> {
        unsafe {
            let list = enumerator().ok()?.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE).ok()?;
            (0..list.GetCount().ok()?).filter_map(|i| list.Item(i).ok()).find(|d| name_of(d).contains("DualSense"))
        }
    }

    fn default_output() -> String {
        unsafe { enumerator().ok().and_then(|e| e.GetDefaultAudioEndpoint(eRender, eConsole).ok()).map_or("aucune".into(), |d| name_of(&d)) }
    }

    /// Joue 200 Hz : haut-parleur à un quart, vibrations à la moitié et aux
    /// trois quarts, rien sur la première voie. Rend les voies du mélange.
    fn play(d: &IMMDevice, stop: &AtomicBool, patience: Duration) -> Result<(u16, u64), String> {
        unsafe {
            let client: IAudioClient = told("carte", d.Activate(CLSCTX_ALL, None))?;
            let mix = told("format", client.GetMixFormat())?;
            let (channels, rate) = ((*mix).nChannels, (*mix).nSamplesPerSec);
            told("ouverture", client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 200_000, 0, mix, None))?;
            CoTaskMemFree(Some(mix as *const _));
            let render: IAudioRenderClient = told("rendu", client.GetService())?;
            let size = told("tampon", client.GetBufferSize())?;
            told("départ", client.Start())?;
            let (begin, mut n) = (Instant::now(), 0u64);
            let volume: IAudioEndpointVolume = told("volume", d.Activate(CLSCTX_ALL, None))?;
            let meter: IAudioMeterInformation = told("niveau", d.Activate(CLSCTX_ALL, None))?;
            let session: ISimpleAudioVolume = told("volume de l'app", client.GetService())?;
            let mut heard = 0f32;
            while !stop.load(SeqCst) && begin.elapsed() < patience {
                let free = size - told("avance", client.GetCurrentPadding())?;
                if free > 0 {
                    let b = told("tampon", render.GetBuffer(free))? as *mut f32;
                    let out = std::slice::from_raw_parts_mut(b, free as usize * channels as usize);
                    for f in out.chunks_exact_mut(channels as usize) {
                        let v = (n as f32 * 200.0 * std::f32::consts::TAU / rate as f32).sin();
                        for (c, s) in f.iter_mut().enumerate() {
                            *s = v * [0.0, 0.25, 0.5, 0.75].get(c).copied().unwrap_or(0.0);
                        }
                        n += 1;
                    }
                    told("rendu", render.ReleaseBuffer(free, 0))?;
                    heard = heard.max(meter.GetPeakValue().unwrap_or(-1.0));
                }
                std::thread::sleep(Duration::from_millis(3));
            }
            let _ = client.Stop();
            println!(
                "  Windows : volume {:.2}, sourdine {:?}, app {:.2} sourdine {:?}, niveau mesuré {heard:.3}",
                volume.GetMasterVolumeLevelScalar().unwrap_or(-1.0),
                volume.GetMute().map(|m| m.as_bool()),
                session.GetMasterVolume().unwrap_or(-1.0),
                session.GetMute().map(|m| m.as_bool()),
            );
            Ok((channels, n))
        }
    }

    fn sound_told(got: &Got, seconds: f64) -> String {
        let peaks: Vec<u32> = got.peaks.iter().map(|p| p.load(SeqCst)).collect();
        format!(
            "{} images en {seconds:.1} s ({:.0} par seconde), plus hauts {peaks:?}, trous {} (plus long {:.1} ms), blocs muets {}",
            got.frames.load(SeqCst),
            got.frames.load(SeqCst) as f64 / seconds,
            got.gaps.load(SeqCst),
            got.longest_us.load(SeqCst) as f64 / 1000.0,
            got.silent_inside.load(SeqCst)
        )
    }

    /// Le même son sur la sortie par défaut, à un niveau inaudible : sert de témoin.
    fn witness() {
        let Ok(d) = enumerator().and_then(|e| told("témoin", unsafe { e.GetDefaultAudioEndpoint(eRender, eConsole) })) else { return };
        println!("témoin, {} :", name_of(&d));
        unsafe {
            if let Ok(v) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                let was = v.GetMute().is_ok_and(|m| m.as_bool());
                let _ = v.SetMute(true, std::ptr::null());
                let _ = play(&d, &AtomicBool::new(false), Duration::from_secs(1));
                let _ = v.SetMute(was, std::ptr::null());
            }
        }
    }

    pub fn whole() -> Done {
        witness();
        let before = default_output();
        println!("sortie par défaut avant : {before}");
        let begin = Instant::now();
        let live = Live::new(0)?;
        println!("branchée en {:?}, port {}", begin.elapsed(), live.attached.as_ref().map_or(0, Attached::port));
        let (pad, t) = until(Duration::from_secs(15), hid).ok_or("aucune manette HID")?;
        println!("manette HID vue après {t:?}");
        let (output, t) = until(Duration::from_secs(15), || card(eRender)).ok_or("aucune carte son")?;
        println!("sortie son vue après {t:?} : {}", name_of(&output));
        println!("micro vu : {}", card(eCapture).map_or("non".into(), |d| name_of(&d)));

        // La toute première fois, Windows pose ses pilotes et redémarre la
        // manette : on l'ouvre de nouveau une fois prête.
        drop(pad);
        let (pad, t) = until(Duration::from_secs(20), || {
            let h = hid()?;
            let mut b = [0u8; 64];
            live.pad.report(&rest(1));
            unsafe { ReadFile(h.0, Some(&mut b), None, None) }.ok().map(|()| h)
        })
        .ok_or("la manette ne se lit pas")?;
        println!("manette lue après {t:?}");

        // Rapports : 500 touches à 250 par seconde, chacune relue par Windows.
        let live_pad = live.pad.clone();
        let sent = Arc::new(Mutex::new(vec![Instant::now(); 256]));
        let times = sent.clone();
        let feeder = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            for i in 0..500u32 {
                let mut r = rest(i as u8);
                r[8] = if i % 2 == 0 { 0x28 } else { 0x08 };
                times.lock().unwrap()[i as usize % 256] = Instant::now();
                live_pad.report(&r);
                std::thread::sleep(Duration::from_millis(4));
            }
            let mut end = rest(0);
            end[10] = 1;
            live_pad.report(&end);
        });
        let (mut delays, mut seen) = (vec![], 0);
        loop {
            let mut b = [0u8; 64];
            let mut n = 0u32;
            told("lecture HID", unsafe { ReadFile(pad.0, Some(&mut b), Some(&mut n), None) })?;
            if b[10] == 1 {
                break;
            }
            if b[8] & 0x20 != 0 || seen > 0 {
                seen += 1;
                delays.push(sent.lock().unwrap()[b[7] as usize].elapsed().as_micros() as u64);
            }
        }
        let _ = feeder.join();
        delays.sort_unstable();
        let at = |p: usize| delays[(delays.len() * p / 100).min(delays.len() - 1)];
        println!("rapports relus : {seen} sur 500 ; délai médian {} µs, 95 % {} µs, 99 % {} µs", at(50), at(95), at(99));

        let mut feature = [0u8; 64];
        feature[0] = 0x20;
        let read = unsafe { HidD_GetFeature(pad.0, feature.as_mut_ptr().cast(), 64) };
        println!("rapport de fonction 0x20 : {read}");
        let mut report = [0u8; 48];
        (report[0], report[1], report[6], report[8]) = (2, 0xa0, 0x64, 0x30);
        told("rapport de sortie", unsafe { WriteFile(pad.0, Some(&report), None, None) })?;
        let arrived = until(Duration::from_secs(2), || live.got.outputs.lock().unwrap().iter().any(|o| o[..] == report[..]).then_some(()));
        println!("rapport de sortie reçu : {}", arrived.is_some());

        let begin = Instant::now();
        let (channels, played) = play(&output, &AtomicBool::new(false), Duration::from_secs(5))?;
        let took = begin.elapsed().as_secs_f64();
        std::thread::sleep(Duration::from_millis(300));
        println!("son joué : {channels} voies, {played} images ; reçu : {}", sound_told(&live.got, took));
        let after = default_output();
        println!("sortie par défaut pendant : {after}");
        drop(pad);
        drop(output);
        drop(live);
        let gone = until(Duration::from_secs(10), || (hid().is_none() && card(eRender).is_none()).then_some(()));
        println!("débranchée, disparue après {:?}", gone.map(|g| g.1));
        println!("sortie par défaut après : {}", default_output());
        let peaks = live_ok(channels, arrived.is_some(), seen, gone.is_some(), &before, &after);
        if peaks.is_empty() { Ok(()) } else { Err(peaks.join(", ")) }
    }

    fn live_ok(channels: u16, output: bool, seen: u32, gone: bool, before: &str, after: &str) -> Vec<&'static str> {
        [
            (channels == 4, "pas quatre voies"),
            (output, "rapport de sortie perdu"),
            (seen >= 495, "rapports perdus"),
            (gone, "la manette reste après le débranchement"),
            (before == after, "la sortie par défaut a changé"),
        ]
        .iter()
        .filter_map(|(ok, why)| (!ok).then_some(*why))
        .collect()
    }

    pub fn again(n: u32) -> Done {
        let (mut slowest, mut bad) = (Duration::ZERO, 0);
        for i in 0..n {
            let begin = Instant::now();
            let live = Live::new(0)?;
            let ready = until(Duration::from_secs(20), || (hid().is_some() && card(eRender).is_some()).then_some(()));
            let took = begin.elapsed();
            slowest = slowest.max(took);
            // Une fois sur deux, débranchée pendant que le son joue.
            let playing = (i % 2 == 1).then(|| {
                let stop = Arc::new(AtomicBool::new(false));
                let s = stop.clone();
                let t = std::thread::spawn(move || card(eRender).map(|d| play(&d, &s, Duration::from_secs(5))));
                std::thread::sleep(Duration::from_millis(1500));
                (stop, t)
            });
            let heard = live.got.frames.load(SeqCst);
            drop(live);
            if let Some((stop, t)) = playing {
                stop.store(true, SeqCst);
                let _ = t.join();
                if heard == 0 {
                    bad += 1;
                    println!("  {i} : aucun son reçu");
                }
            }
            let gone = until(Duration::from_secs(20), || (hid().is_none() && card(eRender).is_none()).then_some(()));
            if ready.is_none() || gone.is_none() {
                bad += 1;
            }
            println!("  {i} : prête {} en {took:?}, partie {:?}, son {heard}", ready.is_some(), gone.map(|g| g.1));
        }
        println!("{n} tours, le plus lent {slowest:?}, {bad} en défaut");
        if bad == 0 { Ok(()) } else { Err(format!("{bad} tours en défaut")) }
    }

    /// kynput lance l'aide et lui parle par son entrée et sa sortie.
    pub fn helper() -> Done {
        use std::io::{Read, Write};
        use std::process::{Command, Stdio};
        let program = told("dossier", std::env::current_exe())?.with_file_name("kybernow-gamepad.exe");
        let before = default_output();
        for turn in 0..2 {
            let mut child = told("aide", Command::new(&program).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn())?;
            let (mut to, mut from) = (child.stdin.take().ok_or("entrée")?, child.stdout.take().ok_or("sortie")?);
            let mut say = move |kind: u8, body: &[u8]| {
                let mut m = (body.len() as u16).to_le_bytes().to_vec();
                m.push(kind);
                m.extend(body);
                to.write_all(&m).and_then(|()| to.flush())
            };
            let mut hello = vec![1u8];
            for f in features() {
                hello.push(f.len() as u8);
                hello.extend(f);
            }
            told("bonjour", say(1, &hello))?;
            let heard = Arc::new((AtomicU64::new(0), AtomicU32::new(0), AtomicU32::new(0)));
            let h = heard.clone();
            let listener = std::thread::spawn(move || {
                let mut head = [0u8; 3];
                while from.read_exact(&mut head).is_ok() {
                    let mut body = vec![0u8; usize::from(u16::from_le_bytes([head[0], head[1]]))];
                    if from.read_exact(&mut body).is_err() {
                        break;
                    }
                    match head[2] {
                        0x81 => println!("  aide prête"),
                        0x82 => println!("  aide : {}", String::from_utf8_lossy(&body)),
                        0x83 => drop(h.1.fetch_add(1, SeqCst)),
                        0x84 => {
                            h.0.fetch_add(body.len() as u64 / 8, SeqCst);
                            for f in body.chunks_exact(8) {
                                h.2.fetch_max(i16::from_le_bytes([f[4], f[5]]).unsigned_abs().into(), SeqCst);
                            }
                        }
                        _ => {}
                    }
                }
            });
            told("rapport", say(2, &rest(0)))?;
            let (d, t) = until(Duration::from_secs(20), || card(eRender)).ok_or("aucune carte son par l'aide")?;
            println!("carte vue après {t:?}");
            // Windows la choisit ; la sortie d'avant revient, et reste.
            let taken = until(Duration::from_secs(5), || (default_output() != before).then_some(())).map(|t| t.1);
            let back = until(Duration::from_secs(10), || (default_output() == before).then_some(())).map(|t| t.1);
            println!("sortie par défaut {before} : prise après {taken:?}, rendue après {back:?}");
            std::thread::sleep(Duration::from_secs(3));
            let now = default_output();
            if now != before {
                return Err(format!("la sortie par défaut est devenue {now}"));
            }
            play(&d, &AtomicBool::new(false), Duration::from_secs(3))?;
            let (frames, peak) = (heard.0.load(SeqCst), heard.2.load(SeqCst));
            println!("reçu de l'aide : {frames} images, vibration gauche au plus {peak}");
            drop(d);
            if turn == 0 {
                drop(say); // kynput raccroche
            } else {
                let _ = child.kill(); // l'aide tombe
            }
            let ended = until(Duration::from_secs(10), || child.try_wait().ok().flatten());
            let gone = until(Duration::from_secs(10), || (hid().is_none() && card(eRender).is_none()).then_some(()));
            println!("aide finie {}, manette partie après {:?}", ended.is_some(), gone.as_ref().map(|g| g.1));
            let _ = child.kill();
            let _ = listener.join();
            if frames < 24_000 || peak < 16_000 || ended.is_none() || gone.is_none() {
                return Err(format!("tour {turn}"));
            }
        }
        Ok(())
    }

    pub fn cut() -> Done {
        let live = Live::new(0)?;
        let (d, _) = until(Duration::from_secs(20), || card(eRender)).ok_or("aucune carte son")?;
        drop(d);
        let t = std::thread::spawn(|| card(eRender).map(|d| play(&d, &AtomicBool::new(false), Duration::from_secs(10))));
        std::thread::sleep(Duration::from_secs(1));
        println!("avant la coupure : {}", sound_told(&live.got, 1.0));
        // Notre côté disparaît d'un coup, comme une Station qui plante.
        let _ = live.pipe.shutdown(Shutdown::Both);
        let begin = Instant::now();
        let end = t.join().map_err(|_| "fil du son")?;
        println!("le jeu l'apprend après {:?} : {:?}", begin.elapsed(), end.map(|r| r.map(|_| "fini sans erreur")));
        let gone = until(Duration::from_secs(20), || (hid().is_none() && card(eRender).is_none()).then_some(()));
        println!("disparue après {:?}", gone.as_ref().map(|g| g.1));
        drop(live);
        // Et une autre se branche aussitôt.
        let next = Live::new(0)?;
        let back = until(Duration::from_secs(20), || (hid().is_some() && card(eRender).is_some()).then_some(()));
        println!("la suivante est là après {:?}", back.as_ref().map(|b| b.1));
        drop(next);
        if gone.is_some() && back.is_some() { Ok(()) } else { Err("après la coupure".into()) }
    }

    pub fn hold(seconds: u32) -> Done {
        let live = Live::new(0)?;
        until(Duration::from_secs(20), || card(eRender)).ok_or("aucune carte son")?;
        let stop = Arc::new(AtomicBool::new(false));
        let (s, pad) = (stop.clone(), live.pad.clone());
        let feeder = std::thread::spawn(move || {
            let mut i = 0u8;
            while !s.load(SeqCst) {
                i = i.wrapping_add(1);
                pad.report(&rest(i));
                std::thread::sleep(Duration::from_millis(4));
            }
        });
        // Un fil qui ne fait que se réveiller : ses retards sont ceux de l'ordinateur, pas les nôtres.
        let (s, late) = (stop.clone(), Arc::new((AtomicU32::new(0), AtomicU64::new(0))));
        let l = late.clone();
        std::thread::spawn(move || {
            while !s.load(SeqCst) {
                let at = Instant::now();
                std::thread::sleep(Duration::from_millis(5));
                let us = at.elapsed().as_micros() as u64;
                l.1.fetch_max(us, SeqCst);
                l.0.fetch_add(u32::from(us > 45_000), SeqCst);
            }
        });
        println!("tenue");
        let begin = Instant::now();
        let mut minutes = 0;
        while begin.elapsed() < Duration::from_secs(seconds.into()) {
            let left = Duration::from_secs(seconds.into()).saturating_sub(begin.elapsed()).min(Duration::from_secs(60));
            match card(eRender).map(|d| play(&d, &AtomicBool::new(false), left)) {
                Some(Ok(_)) => {}
                Some(Err(e)) => println!("  le son s'est arrêté : {e}"),
                None => {
                    println!("  la carte a disparu");
                    std::thread::sleep(Duration::from_secs(1));
                }
            }
            minutes += 1;
            println!(
                "  {minutes} min : {} ; fil témoin : {} retards, le plus long {:.1} ms",
                sound_told(&live.got, begin.elapsed().as_secs_f64()),
                late.0.load(SeqCst),
                late.1.load(SeqCst) as f64 / 1000.0
            );
        }
        stop.store(true, SeqCst);
        let _ = feeder.join();
        Ok(())
    }
}
