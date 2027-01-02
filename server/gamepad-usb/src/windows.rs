//! Station Windows : le pilote libre usbip-win2 (github.com/vadimgrn/usbip-win2,
//! BSD-2, signé par Microsoft) présente la manette ; nous la tenons.
//!
//! **La pose n'est pas celle de son installateur.** Le sien met son filtre sur
//! tous les concentrateurs USB 3 de l'ordinateur, et les redémarre : clavier et
//! souris coupés un instant, et des ordinateurs qui ne démarraient plus. Ici,
//! le filtre, service à part, n'est inscrit que sur le concentrateur de notre
//! contrôleur virtuel : aucun port réel n'est touché.
//!
//! **Le mode de réception fautif** de la 0.9.8.1 (écran bleu 0x4E, réception
//! sans copie) n'est jamais demandé : voir [`attach`].
//!
//! Le pilote vient à nous par TCP : sur 127.0.0.1, un port au hasard ouvert le
//! temps d'un branchement, et la connexion doit être celle du système
//! ([`Listener::accept`]).

use std::ffi::c_void;
use std::io;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::NetworkManagement::IpHelper::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Services::*;
use windows_sys::core::GUID;

/// Le contrôleur que nous créons : son nom le dit à nous, pour le retrait.
const NODE: &str = "KYBERNOW_USB";
/// L'identifiant qu'attend le pilote.
const HARDWARE: &str = "ROOT\\USBIP_WIN2\\UDE";
const FILTER: &str = "KyberNowUsbFilter";
const USB_CLASS: GUID = GUID::from_u128(0x36fc9e60_c465_11cf_8056_444553540000);
const VHCI: GUID = GUID::from_u128(0xb4030c06_dc5f_4fcc_87eb_e5515a0935c0);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn last(what: &str) -> io::Error {
    let e = io::Error::last_os_error();
    io::Error::new(e.kind(), format!("{what} : {e}"))
}

fn check(ok: i32, what: &str) -> io::Result<()> {
    if ok != 0 { Ok(()) } else { Err(last(what)) }
}

fn config(rc: u32, what: &str) -> io::Result<()> {
    if rc == CR_SUCCESS { Ok(()) } else { Err(io::Error::other(format!("{what} : CR {rc:#x}"))) }
}

// --- Branchement

/// Attend la connexion du pilote, et d'elle seule.
pub struct Listener(TcpListener);

impl Listener {
    pub fn new() -> io::Result<Self> {
        Ok(Self(TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?))
    }

    pub fn port(&self) -> io::Result<u16> {
        Ok(self.0.local_addr()?.port())
    }

    /// Une connexion d'un autre programme est refusée : le pilote se connecte
    /// depuis le noyau, au nom du processus « System » (4).
    pub fn accept(&self, patience: Duration) -> io::Result<TcpStream> {
        self.0.set_nonblocking(true)?;
        let end = Instant::now() + patience;
        loop {
            match self.0.accept() {
                Ok((stream, peer)) if owner(peer, stream.local_addr()?)? == 4 => {
                    stream.set_nonblocking(false)?;
                    stream.set_nodelay(true)?;
                    return Ok(stream);
                }
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && Instant::now() < end => std::thread::sleep(Duration::from_millis(2)),
                Err(e) => return Err(e),
            }
        }
    }
}

/// Le processus qui tient l'autre bout d'une connexion locale (0 : inconnu).
fn owner(from: SocketAddr, to: SocketAddr) -> io::Result<u32> {
    let (SocketAddr::V4(from), SocketAddr::V4(to)) = (from, to) else { return Ok(0) };
    let mut size = 0u32;
    for _ in 0..8 {
        let mut table = vec![0u32; size as usize / 4 + 1];
        // SAFETY: `size` octets au plus sont écrits dans la table.
        let rc = unsafe { GetExtendedTcpTable(table.as_mut_ptr().cast(), &mut size, 0, 2, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) };
        match rc {
            NO_ERROR => {
                // SAFETY: table remplie par l'appel : un nombre, puis autant de lignes de 24 octets.
                let rows = unsafe {
                    let t = table.as_ptr().cast::<MIB_TCPTABLE_OWNER_PID>();
                    std::slice::from_raw_parts((&raw const (*t).table).cast::<MIB_TCPROW_OWNER_PID>(), (*t).dwNumEntries as usize)
                };
                let port = |v: u32| u16::from_be(v as u16);
                let found = rows.iter().find(|r| {
                    port(r.dwLocalPort) == from.port()
                        && port(r.dwRemotePort) == to.port()
                        && r.dwLocalAddr == u32::from_ne_bytes(from.ip().octets())
                });
                return Ok(found.map_or(0, |r| r.dwOwningPid));
            }
            ERROR_INSUFFICIENT_BUFFER => {}
            e => return Err(io::Error::from_raw_os_error(e as i32)),
        }
    }
    Ok(0)
}

struct Controller(HANDLE);

impl Drop for Controller {
    fn drop(&mut self) {
        // SAFETY: descripteur ouvert par nous.
        unsafe { CloseHandle(self.0) };
    }
}

impl Controller {
    fn open() -> io::Result<Self> {
        let mut size = 0u32;
        // SAFETY: tailles données et reçues comme le demande l'interface.
        let list = unsafe {
            config(CM_Get_Device_Interface_List_SizeW(&mut size, &VHCI, null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT), "liste")?;
            let mut list = vec![0u16; size as usize];
            config(CM_Get_Device_Interface_ListW(&VHCI, null(), list.as_mut_ptr(), size, CM_GET_DEVICE_INTERFACE_LIST_PRESENT), "liste")?;
            list
        };
        if list.first().is_none_or(|c| *c == 0) {
            return Err(io::Error::new(io::ErrorKind::NotFound, "pas de contrôleur USB virtuel"));
        }
        // SAFETY: nom terminé par un zéro.
        let h = unsafe {
            CreateFileW(list.as_ptr(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, null(), OPEN_EXISTING, 0, null_mut())
        };
        if h == INVALID_HANDLE_VALUE { Err(last("contrôleur USB virtuel")) } else { Ok(Self(h)) }
    }

    fn order(&self, function: u32, body: &mut [u8]) -> io::Result<()> {
        // CTL_CODE(FILE_DEVICE_UNKNOWN, function, METHOD_BUFFERED, FILE_READ_DATA | FILE_WRITE_DATA)
        let code = 0x22 << 16 | 3 << 14 | function << 2;
        let mut back = 0u32;
        let n = body.len() as u32;
        // SAFETY: le même tampon à l'aller et au retour, à sa taille.
        let ok = unsafe { DeviceIoControl(self.0, code, body.as_ptr().cast(), n, body.as_mut_ptr().cast(), n, &mut back, null_mut()) };
        check(ok, "ordre au contrôleur USB virtuel")
    }
}

/// Une manette branchée ; lâchée, elle se débranche.
pub struct Attached {
    port: i32,
}

/// Demande au pilote de brancher la manette `name` qui attend sur `port`. Ne
/// rend la main qu'une fois la connexion faite : le serveur répond d'un autre
/// fil. `serial` : 15 lettres ou chiffres au plus, toujours les mêmes pour une
/// même manette, sinon Windows en crée une nouvelle à chaque fois.
pub fn attach(port: u16, name: &str, serial: &str) -> io::Result<Attached> {
    // struct plugin_hardware (include/usbip/vhci.h, 0.9.8.1) : taille, port,
    // empreinte, busid[32], service[32], host[1025], serial[16], wsk_events.
    const SIZE: usize = 1124;
    let mut b = [0u8; SIZE];
    b[..4].copy_from_slice(&(SIZE as u32).to_ne_bytes());
    let mut put = |at: usize, room: usize, text: &str| {
        let n = text.len().min(room - 1);
        b[at..at + n].copy_from_slice(&text.as_bytes()[..n]);
    };
    put(12, 32, name);
    put(44, 32, &port.to_string());
    put(76, 1025, "127.0.0.1");
    put(1104, 16, serial);
    // Réception par événements : l'autre mode, sans copie, a l'écran bleu.
    b[1120] = 1;
    // Une fois, sans réessayer : la manette est à nous ou n'est pas.
    Controller::open()?.order(0x806, &mut b)?;
    Ok(Attached { port: i32::from_ne_bytes(b[4..8].try_into().unwrap()) })
}

impl Attached {
    pub fn port(&self) -> i32 {
        self.port
    }
}

impl Drop for Attached {
    fn drop(&mut self) {
        let mut b = [0u8; 8];
        b[..4].copy_from_slice(&8u32.to_ne_bytes());
        b[4..].copy_from_slice(&self.port.to_ne_bytes());
        let _ = Controller::open().and_then(|c| c.order(0x801, &mut b));
    }
}

// --- Pose et retrait (administrateur)

/// Une liste de périphériques de Windows, rendue à la fin.
struct Devices(HDEVINFO);

impl Drop for Devices {
    fn drop(&mut self) {
        // SAFETY: liste ouverte par nous.
        unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

impl Devices {
    fn of(enumerator: &str) -> io::Result<Self> {
        // SAFETY: nom terminé par un zéro.
        let h = unsafe { SetupDiGetClassDevsW(null(), wide(enumerator).as_ptr(), null_mut(), DIGCF_ALLCLASSES) };
        if h == INVALID_HANDLE_VALUE as HDEVINFO { Err(last("liste des périphériques")) } else { Ok(Self(h)) }
    }

    fn each(&self) -> impl Iterator<Item = SP_DEVINFO_DATA> + '_ {
        (0..).map_while(|i| {
            let mut d = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            // SAFETY: structure à sa taille.
            (unsafe { SetupDiEnumDeviceInfo(self.0, i, &mut d) } != 0).then_some(d)
        })
    }

    fn text(&self, d: &SP_DEVINFO_DATA, property: u32) -> Vec<String> {
        let mut b = vec![0u16; 2048];
        // SAFETY: tampon à sa taille.
        let ok = unsafe { SetupDiGetDeviceRegistryPropertyW(self.0, d, property, null_mut(), b.as_mut_ptr().cast(), b.len() as u32 * 2, null_mut()) };
        if ok == 0 {
            return vec![];
        }
        b.split(|c| *c == 0).take_while(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
    }
}

fn instance(node: u32) -> String {
    let mut b = [0u16; 260];
    // SAFETY: tampon à sa taille.
    if unsafe { CM_Get_Device_IDW(node, b.as_mut_ptr(), b.len() as u32, 0) } != CR_SUCCESS {
        return String::new();
    }
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
}

fn ours(d: &SP_DEVINFO_DATA) -> bool {
    instance(d.DevInst).to_ascii_uppercase().starts_with(&format!("ROOT\\{NODE}\\"))
}

/// Ce périphérique (son identifiant) est-il au bout de notre contrôleur ?
pub(crate) fn on_our_controller(id: &str) -> bool {
    let mut node = 0u32;
    // SAFETY: nom terminé par un zéro, réponse simple.
    let mut rc = unsafe { CM_Locate_DevNodeW(&mut node, wide(id).as_ptr(), CM_LOCATE_DEVNODE_NORMAL) };
    let ours = format!("ROOT\\{NODE}\\");
    while rc == CR_SUCCESS {
        if instance(node).to_ascii_uppercase().starts_with(&ours) {
            return true;
        }
        let mut parent = 0u32;
        // SAFETY: réponse simple.
        rc = unsafe { CM_Get_Parent(&mut parent, node, 0) };
        node = parent;
    }
    false
}

/// Ce que l'ordinateur a déjà.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Present {
    pub ours: bool,
    /// Posé par un autre programme : ni à remplacer, ni à retirer.
    pub others: bool,
}

pub fn present() -> io::Result<Present> {
    let list = Devices::of("ROOT")?;
    let mut p = Present::default();
    for d in list.each() {
        if list.text(&d, SPDRP_HARDWAREID).iter().any(|id| id.eq_ignore_ascii_case(HARDWARE)) {
            if ours(&d) { p.ours = true } else { p.others = true }
        }
    }
    Ok(p)
}

/// Pose le contrôleur virtuel, puis le filtre sur son seul concentrateur.
/// `folder` tient les fichiers du projet tels quels, déjà contrôlés :
/// `usbip2_ude.inf`, `.sys`, `.cat`, `usbip2_filter.sys`. `true` : Windows
/// demande un redémarrage.
pub fn install(folder: &Path, log: &mut dyn FnMut(String)) -> io::Result<bool> {
    let before = present()?;
    if before.others {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, "usbip-win2 est déjà posé par un autre programme"));
    }
    if before.ours {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, "déjà posé"));
    }
    let mut reboot = 0i32;
    // SAFETY: chaînes terminées par un zéro, structures à leur taille, liste rendue par `Devices`.
    unsafe {
        let h = SetupDiCreateDeviceInfoList(&USB_CLASS, null_mut());
        if h == INVALID_HANDLE_VALUE as HDEVINFO {
            return Err(last("liste"));
        }
        let list = Devices(h);
        let mut d = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
        check(SetupDiCreateDeviceInfoW(list.0, wide(NODE).as_ptr(), &USB_CLASS, null(), null_mut(), DICD_GENERATE_ID, &mut d), "nouveau contrôleur")?;
        let id: Vec<u16> = wide(HARDWARE).into_iter().chain([0]).collect();
        check(SetupDiSetDeviceRegistryPropertyW(list.0, &mut d, SPDRP_HARDWAREID, id.as_ptr().cast(), id.len() as u32 * 2), "identifiant")?;
        check(SetupDiCallClassInstaller(DIF_REGISTERDEVICE, list.0, &d), "inscription")?;
        log(format!("contrôleur inscrit : {}", instance(d.DevInst)));
        let inf = folder.join("usbip2_ude.inf");
        if UpdateDriverForPlugAndPlayDevicesW(null_mut(), wide(HARDWARE).as_ptr(), wide(&inf.to_string_lossy()).as_ptr(), INSTALLFLAG_FORCE, &mut reboot) == 0 {
            let e = last("pilote du contrôleur");
            SetupDiCallClassInstaller(DIF_REMOVE, list.0, &d);
            return Err(e);
        }
        log("pilote du contrôleur posé".into());
        let filtered = hub_of(d.DevInst).and_then(|hub| filter(hub, folder, log));
        if let Err(e) = filtered {
            let _ = remove(log);
            return Err(e);
        }
    }
    Ok(reboot != 0)
}

/// Le concentrateur de notre contrôleur, une fois démarré.
fn hub_of(controller: u32) -> io::Result<u32> {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        let (mut hub, mut status, mut problem) = (0u32, 0u32, 0u32);
        // SAFETY: réponses simples, vivantes pendant l'appel.
        let ready = unsafe {
            CM_Get_Child(&mut hub, controller, 0) == CR_SUCCESS
                && CM_Get_DevNode_Status(&mut status, &mut problem, hub, 0) == CR_SUCCESS
                && status & DN_STARTED != 0
        };
        if ready {
            return Ok(hub);
        }
        if Instant::now() > end {
            return Err(io::Error::new(io::ErrorKind::TimedOut, format!("le concentrateur virtuel ne démarre pas (problème {problem})")));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn filter_file() -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    Path::new(&root).join("System32\\drivers").join(format!("{FILTER}.sys"))
}

/// Un accès au gestionnaire de services, ou à un service.
struct Service(SC_HANDLE);

impl Drop for Service {
    fn drop(&mut self) {
        // SAFETY: descripteur ouvert par nous.
        unsafe { CloseServiceHandle(self.0) };
    }
}

fn manager() -> io::Result<Service> {
    // SAFETY: gestionnaire local.
    let m = unsafe { OpenSCManagerW(null(), null(), SC_MANAGER_ALL_ACCESS) };
    if m.is_null() { Err(last("services")) } else { Ok(Service(m)) }
}

fn filter(hub: u32, folder: &Path, log: &mut dyn FnMut(String)) -> io::Result<()> {
    std::fs::copy(folder.join("usbip2_filter.sys"), filter_file())?;
    let m = manager()?;
    let path = format!("\\SystemRoot\\System32\\drivers\\{FILTER}.sys");
    // SAFETY: chaînes terminées par un zéro.
    let s = unsafe {
        CreateServiceW(
            m.0,
            wide(FILTER).as_ptr(),
            wide("KyberNow : manette USB (filtre usbip-win2)").as_ptr(),
            SERVICE_ALL_ACCESS,
            SERVICE_KERNEL_DRIVER,
            SERVICE_DEMAND_START,
            SERVICE_ERROR_NORMAL,
            wide(&path).as_ptr(),
            null(),
            null_mut(),
            null(),
            null(),
            null(),
        )
    };
    if s.is_null() {
        return Err(last("service du filtre"));
    }
    drop(Service(s));
    let list: Vec<u16> = wide(FILTER).into_iter().chain([0]).collect();
    // SAFETY: liste de chaînes terminée par deux zéros, à sa taille.
    let rc = unsafe { CM_Set_DevNode_Registry_PropertyW(hub, CM_DRP_UPPERFILTERS, list.as_ptr().cast(), list.len() as u32 * 2, 0) };
    config(rc, "filtre du concentrateur")?;
    log(format!("filtre inscrit sur {} seulement", instance(hub)));
    // Ce concentrateur-là redémarre, rien n'y est branché ; aucun autre.
    // SAFETY: nœud existant.
    unsafe {
        config(CM_Disable_DevNode(hub, 0), "arrêt du concentrateur virtuel")?;
        config(CM_Enable_DevNode(hub, 0), "reprise du concentrateur virtuel")?;
    }
    let mut parent = 0u32;
    // SAFETY: réponse simple.
    config(unsafe { CM_Get_Parent(&mut parent, hub, 0) }, "contrôleur")?;
    hub_of(parent)?;
    log("concentrateur virtuel prêt".into());
    Ok(())
}

/// Retire tout ce que [`install`] a posé, et rien d'autre. `true` : Windows
/// demande un redémarrage.
pub fn remove(log: &mut dyn FnMut(String)) -> io::Result<bool> {
    let mut reboot = 0i32;
    let list = Devices::of("ROOT")?;
    let mut inf = None;
    for d in list.each().filter(ours) {
        let name = instance(d.DevInst);
        inf = driver_inf(&list, &d).or(inf);
        let mut again = 0i32;
        // SAFETY: nœud énuméré à l'instant.
        check(unsafe { DiUninstallDevice(null_mut(), list.0, &d, 0, &mut again) }, "retrait du contrôleur")?;
        reboot |= again;
        log(format!("contrôleur retiré : {name}"));
    }
    if let Some(inf) = inf.filter(|_| !present().is_ok_and(|p| p.others)) {
        // SAFETY: nom terminé par un zéro.
        match check(unsafe { SetupUninstallOEMInfW(wide(&inf).as_ptr(), SUOI_FORCEDELETE, null()) }, "paquet du pilote") {
            Ok(()) => log(format!("paquet retiré : {inf}")),
            Err(e) => log(e.to_string()),
        }
    }
    let m = manager()?;
    // SAFETY: nom terminé par un zéro ; descripteur rendu par `Service`.
    unsafe {
        let s = OpenServiceW(m.0, wide(FILTER).as_ptr(), SERVICE_ALL_ACCESS);
        if !s.is_null() {
            let s = Service(s);
            let mut status = SERVICE_STATUS::default();
            ControlService(s.0, SERVICE_CONTROL_STOP, &mut status);
            check(DeleteService(s.0), "service du filtre")?;
            log("service du filtre retiré".into());
        }
    }
    match std::fs::remove_file(filter_file()) {
        Ok(()) => log("fichier du filtre retiré".into()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => {
            log(format!("fichier du filtre : {e} (retiré au prochain démarrage)"));
            // SAFETY: nom terminé par un zéro.
            unsafe { MoveFileExW(wide(&filter_file().to_string_lossy()).as_ptr(), null(), MOVEFILE_DELAY_UNTIL_REBOOT) };
            reboot = 1;
        }
    }
    Ok(reboot != 0)
}

/// Le paquet (`oemNN.inf`) d'un périphérique, lu dans sa clé de pilote.
fn driver_inf(list: &Devices, d: &SP_DEVINFO_DATA) -> Option<String> {
    use windows_sys::Win32::System::Registry::*;
    let key = format!("SYSTEM\\CurrentControlSet\\Control\\Class\\{}", list.text(d, SPDRP_DRIVER).first()?);
    let (mut b, mut size) = ([0u16; 260], 520u32);
    // SAFETY: tampon à sa taille.
    let rc = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, wide(&key).as_ptr(), wide("InfPath").as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr().cast::<c_void>(), &mut size)
    };
    let name = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0)?]);
    (rc == 0 && name.to_ascii_lowercase().starts_with("oem")).then_some(name)
}
