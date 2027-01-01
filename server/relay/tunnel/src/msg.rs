//! Les messages du tunnel (docs/relais.md, « Trames et messages ») : un objet
//! JSON par trame, dont le champ `t` donne le type. Un type inconnu devient
//! [`Msg::Unknown`] et un champ inconnu est ignoré : on ajoute sans casser.

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use crate::access::PublicKey;

/// Qui se présente au relais.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Une Station (Admin), reconnue à son certificat client.
    Station,
    /// Une app (ou une connexion qui ne sert qu'à `status`).
    Client,
}

/// Ce qu'une app demande en ouvrant un flux.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Service {
    /// Admin, en TLS de bout en bout (le tunnel ne voit que des octets).
    AdminTls,
    /// Kyber en TCP : contrôle HTTPS de kycontroller, WebSocket.
    KyberTcp,
    /// Une console PlayStation du réseau de la Station, en TCP (session,
    /// canal de contrôle, association) : `to`, `host_id` et `port` disent
    /// laquelle et où (docs/relais.md, « Consoles PlayStation »). Un relais
    /// d'avant les consoles ne connaît pas ce service et coupe le flux.
    ConsoleTcp,
}

impl Service {
    pub fn kind(self) -> StreamKind {
        match self {
            Service::AdminTls => StreamKind::AdminTls,
            Service::KyberTcp => StreamKind::KyberTcp,
            Service::ConsoleTcp => StreamKind::ConsoleTcp,
        }
    }
}

/// Vers quoi va un flux UDP ou une connexion TCP relayée (`to`) : Kyber
/// (ou absent, comme avant les consoles) ou une console.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum To {
    Kyber,
    Console,
    /// Le tunnel lui-même : échos et marques de la connexion directe
    /// (docs/connexion-directe.md) ; rien n'atteint Kyber.
    Tunnel,
}

/// Une console PlayStation vue par la Station : son identifiant (`host-id`)
/// et le port voulu. La Station ne joint que l'adresse qu'elle a trouvée
/// elle-même pour cet identifiant, jamais une adresse donnée par l'app.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ConsoleTarget {
    pub host_id: String,
    pub port: u16,
}

impl ConsoleTarget {
    pub fn new(host_id: impl Into<String>, port: u16) -> Self {
        ConsoleTarget { host_id: host_id.into(), port }
    }

    /// Les champs `to`, `host_id`, `port` d'un message.
    pub fn fields(target: Option<&ConsoleTarget>) -> (Option<To>, Option<String>, Option<u16>) {
        match target {
            Some(t) => (Some(To::Console), Some(t.host_id.clone()), Some(t.port)),
            None => (None, None, None),
        }
    }

    /// La console d'un message (`to: "console"` avec `host_id` et `port`) ;
    /// `Err` pour un `to: "console"` incomplet (à refuser, jamais à prendre pour Kyber).
    #[allow(clippy::result_unit_err)]
    pub fn from_fields(to: Option<To>, host_id: &Option<String>, port: Option<u16>) -> Result<Option<ConsoleTarget>, ()> {
        match (to, host_id, port) {
            (None | Some(To::Kyber), _, _) => Ok(None),
            (Some(To::Console), Some(h), Some(p)) if !h.is_empty() && p != 0 => Ok(Some(ConsoleTarget { host_id: h.clone(), port: p })),
            (Some(To::Console | To::Tunnel), _, _) => Err(()),
        }
    }
}

/// Ce que la Station reçoit dans l'en-tête d'un flux (écrit par le relais).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamKind {
    /// Une app vers Admin, TLS de bout en bout.
    AdminTls,
    /// Un navigateur vers Admin, déchiffré par le relais : HTTP/1.1 en clair.
    AdminHttp,
    /// Un navigateur (ou l'autorité de certification) vers Admin, TLS de bout
    /// en bout jusqu'à la Station : les octets tels quels depuis le
    /// `ClientHello` (docs/relais.md, « Navigateur chiffré de bout en bout »).
    /// Seulement vers une Station qui a annoncé `browser_tls`.
    BrowserTls,
    /// kyclient vers Kyber, en TCP.
    KyberTcp,
    /// Une app vers une console PlayStation du réseau de la Station, en TCP.
    ConsoleTcp,
}

impl StreamKind {
    pub fn as_str(self) -> &'static str {
        match self {
            StreamKind::AdminTls => "admin_tls",
            StreamKind::AdminHttp => "admin_http",
            StreamKind::BrowserTls => "browser_tls",
            StreamKind::KyberTcp => "kyber_tcp",
            StreamKind::ConsoleTcp => "console_tcp",
        }
    }
}

/// Codes d'erreur du relais (`error.code`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Version,
    BadRequest,
    UnknownStation,
    TooMany,
    Banned,
    Replaced,
    NoCode,
    NotBound,
    /// Le relais ne tient pas de comptes KyberNow (`attach_request`, `enroll`).
    NoAccounts,
    /// Le jeton d'enrôlement est refusé (`enroll`) ; `message` : `unknown`,
    /// `expired`, `revoked` ou `used_up`.
    EnrollRefused,
    /// Relais à appareils approuvés (docs/relais-prive-et-sso.md, 3) : cet
    /// appareil attend l'accord du gestionnaire ; `message` : son code.
    ApprovalPending,
    /// Le gestionnaire a refusé cet appareil ; `message` : son code.
    ApprovalDenied,
    #[serde(other)]
    Other,
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::Version => "version",
            ErrorCode::BadRequest => "bad_request",
            ErrorCode::UnknownStation => "unknown_station",
            ErrorCode::TooMany => "too_many",
            ErrorCode::Banned => "banned",
            ErrorCode::Replaced => "replaced",
            ErrorCode::NoCode => "no_code",
            ErrorCode::NotBound => "not_bound",
            ErrorCode::NoAccounts => "no_accounts",
            ErrorCode::EnrollRefused => "enroll_refused",
            ErrorCode::ApprovalPending => "approval_pending",
            ErrorCode::ApprovalDenied => "approval_denied",
            ErrorCode::Other => "other",
        }
    }
}

/// `hello` : le premier message d'un bout, sur le flux des messages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub v: u32,
    pub role: Role,
    /// App : la Station voulue (absente pour une connexion qui ne sert qu'à `status`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub station: Option<String>,
    /// App : le jeton du tunnel, d'où le relais tire l'identifiant du client.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// Station : l'empreinte d'Admin (`sha256:aa:bb:…`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub admin_fp: Option<String>,
    /// Station : signature Ed25519 de `admin_fp` (voir [`crate::lookup::sig_message`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sig: Option<String>,
    /// Station : les codes à garder, après une reconnexion.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub codes: Vec<String>,
    /// Version du logiciel (Admin, app), pour les journaux du relais.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// Station : les adresses d'Admin sur le réseau (`https://192.168.1.20:8443`), montrées aux
    /// seuls gérants de l'ordinateur (docs/comptes.md, « Admin depuis KyberNow Share »).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub admin_lan: Vec<String>,
    /// Station : « Admin à distance » est allumé.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub remote_admin: bool,
    /// Station : elle sert les flux `browser_tls` (0.11.8).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub browser_tls: bool,
    /// Station : elle tient un certificat valable pour `<id>.<tls_zone>`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tls_ready: bool,
    /// App : sa clé d'appareil et sa preuve, pour un relais à appareils approuvés
    /// (docs/relais-prive-et-sso.md, 3 ; [`crate::device`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<crate::device::DeviceProof>,
    /// App invitée d'un partage : le code qui l'a fait entrer. Un relais à appareils
    /// approuvés laisse passer les invités de ses Stations acceptées.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share_code: Option<String>,
    /// Veut savoir quelle adresse le relais lui voit (`observed`, 0.90).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub observe: bool,
}

/// `welcome` : la réponse du relais à `hello`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Welcome {
    pub v: u32,
    /// L'identifiant de la Station, ou celui du client.
    pub id: String,
    /// La version du relais.
    #[serde(default)]
    pub relay: String,
    /// App : la Station est-elle connectée au relais.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub online: Option<bool>,
    /// Station : les codes de `hello` que le relais a gardés.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub codes: Vec<String>,
}

/// `error` : un refus du relais, réponse à une demande (`req`) ou non.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ErrorMsg {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub req: Option<u32>,
    pub code: ErrorCode,
    /// Pour les journaux, jamais affiché tel quel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Un nom de porteur bien formé : 64 lettres, chiffres, `-` ou `_` au plus. La
/// Station le donne à l'app avec l'accès à Kyber (`holder`) ; le relais le fait
/// suivre sans rien y lire.
pub fn holder_ok(holder: &str) -> bool {
    (1..=64).contains(&holder.len()) && holder.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

/// L'en-tête d'un flux vers la Station : écrit par le relais seul.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamHeader {
    pub v: u32,
    pub kind: StreamKind,
    /// L'identifiant du client (app ou connexion du navigateur).
    pub client: String,
    /// Son adresse publique, vue par le relais.
    pub ip: IpAddr,
    /// Navigateur : le nom demandé (`<id>.share.kybernow.app`).
    #[serde(default)]
    pub host: Option<String>,
    /// `console_tcp` : `"console"`, la console (`host_id`) et son port.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<To>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// `kyber_tcp` : à quel porteur est ce flux, tel que l'app le désigne.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holder: Option<String>,
}

impl StreamHeader {
    /// L'en-tête d'un flux vers Admin ou Kyber (sans console).
    pub fn new(kind: StreamKind, client: impl Into<String>, ip: IpAddr, host: Option<String>) -> Self {
        StreamHeader { v: 1, kind, client: client.into(), ip, host, to: None, host_id: None, port: None, holder: None }
    }

    /// L'en-tête d'un flux vers une console (`console_tcp`).
    pub fn console_tcp(client: impl Into<String>, ip: IpAddr, target: &ConsoleTarget) -> Self {
        let (to, host_id, port) = ConsoleTarget::fields(Some(target));
        StreamHeader { to, host_id, port, ..StreamHeader::new(StreamKind::ConsoleTcp, client, ip, None) }
    }

    /// La console d'un flux `console_tcp` ; `None` sinon, ou incomplète.
    pub fn console(&self) -> Option<ConsoleTarget> {
        ConsoleTarget::from_fields(self.to, &self.host_id, self.port).ok().flatten()
    }
}

/// À qui une Station est rattachée (docs/comptes.md, « Rattacher une Station »).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachOwner {
    /// `person`, ou `organization` (lot 5).
    pub kind: String,
    /// L'identifiant du compte (ou de l'organisation) chez le relais.
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

/// `attached` : la Station est rattachée à un compte. Envoyé par le relais
/// quand le rattachement est confirmé dans la console, et en réponse à
/// `attach_status` (`req`) : la Station épingle `keys` pour `relay`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attached {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub req: Option<u32>,
    /// Le nom du relais, tel qu'il l'écrit dans ses jetons (`relay`).
    pub relay: String,
    /// Le compte qui a rattaché.
    pub account: String,
    pub owner: AttachOwner,
    /// Les clés de signature publiées (`GET /v1/keys`) : une, ou deux pendant une rotation.
    pub keys: Vec<PublicKey>,
}

/// L'écran de cette Station s'ouvre-t-il dans un navigateur, et est-il libre
/// (docs/ouvrir-dans-le-navigateur.md) ? Jamais qui s'en sert.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenStatus {
    /// `ready`, sinon pourquoi pas : `off` (accès hors de chez vous ou comptes
    /// coupés), `suspended`, `no_certificate`, `no_key`.
    pub open: String,
    /// `free`, `busy` ou `lent`.
    pub state: String,
    /// Occupé ou prêté depuis (secondes Unix).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<u64>,
    /// Prêté jusqu'à (secondes Unix).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<u64>,
    /// Les comptes qui ont une clé pour l'ouvrir. Le relais ne le montre à personne : il dit seulement à
    /// chacun s'il en a une.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accounts: Option<Vec<String>>,
}

/// Une session d'écran en cours, dans `screen_renew`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenAsk {
    /// La session : le `nonce` du jeton qui l'a ouverte.
    pub id: String,
    pub account: String,
    pub browser: String,
}

/// Quelqu'un qui a un droit sur cet ordinateur, dans `people_list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonWithRight {
    pub account: String,
    #[serde(default)]
    pub name: String,
}

/// Le repère d'un compte : `len` signes de son identifiant public, qui ne disent rien de lui.
pub fn account_mark(account: &str, len: usize) -> String {
    account.strip_prefix("acc_").unwrap_or(account).chars().filter(char::is_ascii_alphanumeric).take(len).collect::<String>().to_uppercase()
}

/// Le repère que [`tell_apart`] a mis à ce nom.
pub fn mark_of(name: &str) -> Option<&str> {
    name.rsplit_once(" · ").map(|(_, mark)| mark)
}

/// La lettre latine que `c` a l'air d'être : sans accent, et depuis le grec, le cyrillique ou les formes pleines
/// quand elles se dessinent pareil. Trop rapprocher ne fait que donner un repère de plus.
fn looks_like(c: char) -> char {
    // Les formes pleines : « Ａ » est « A ».
    let c = match c {
        '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
        _ => c,
    };
    // Majuscule et minuscule donnent la même lettre : celle de la majuscule, qui commence les noms.
    match c.to_lowercase().next().unwrap_or(c) {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' | 'а' | 'α' => 'a',
        'в' | 'β' => 'b',
        'ç' | 'ć' | 'č' | 'с' | 'ϲ' => 'c',
        'ԁ' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'ě' | 'е' | 'ё' | 'є' | 'ε' => 'e',
        'һ' | 'н' | 'η' => 'h',
        // « I », « l » et « 1 » ne se distinguent pas toujours.
        'i' | 'l' | '1' | 'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' | 'ı' | 'ł' | 'і' | 'ї' | 'ӏ' | 'ι' => 'l',
        'ј' => 'j',
        'к' | 'κ' => 'k',
        'м' | 'μ' => 'm',
        'ñ' | 'ń' | 'ň' | 'ν' => 'n',
        '0' | 'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' | 'о' | 'ο' | 'σ' => 'o',
        'р' | 'ρ' => 'p',
        'ԛ' => 'q',
        'ś' | 'š' | 'ș' | 'ş' | 'ѕ' => 's',
        'т' | 'τ' | 'ț' | 'ţ' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ѵ' => 'v',
        'ԝ' | 'ω' => 'w',
        'х' | 'χ' => 'x',
        'ý' | 'ÿ' | 'у' | 'υ' => 'y',
        'ź' | 'ż' | 'ž' | 'ζ' => 'z',
        c => c,
    }
}

/// Ce qui se lit d'un nom : ses lettres et ses chiffres, comme on les voit ; à défaut, le nom lui-même.
pub fn read_as(name: &str) -> String {
    let key: String = name.chars().filter(|c| c.is_alphanumeric()).map(looks_like).collect();
    if key.is_empty() { name.trim().to_string() } else { key }
}

/// Ajoute à ceux qui portent le même nom leur repère : « Ana · 8IGY ». Un compte sans nom le reste.
pub fn tell_apart(people: &mut [PersonWithRight]) {
    let mut twins: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, p) in people.iter().enumerate().filter(|(_, p)| !p.name.trim().is_empty()) {
        twins.entry(read_as(&p.name)).or_default().push(i);
    }
    for group in twins.into_values().filter(|g| g.len() > 1) {
        let marks = |len| group.iter().map(|&i| account_mark(&people[i].account, len)).collect::<Vec<_>>();
        let marks = (4..16).map(marks).find(|m| m.iter().collect::<HashSet<_>>().len() == m.len()).unwrap_or_else(|| marks(16));
        for (i, mark) in group.into_iter().zip(marks) {
            people[i].name = format!("{} · {mark}", people[i].name.trim());
        }
    }
}

/// La réponse pour une session : un jeton « continuer », ou rien (elle finit).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenAnswer {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// Sans jeton, pourquoi, quand ce n'est pas un droit retiré : [`SIGNED_OUT`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// La session du relais qui avait ouvert l'écran est finie (déconnexion, reconnexion, échéance) :
/// se reconnecter suffit pour rouvrir.
pub const SIGNED_OUT: &str = "signed_out";

fn is_false(b: &bool) -> bool {
    !b
}

/// Tous les messages, sur le flux des messages et en tête des autres flux.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Msg {
    Hello(Hello),
    Welcome(Welcome),
    Error(ErrorMsg),
    Reserve {
        req: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        preferred: Option<String>,
    },
    Reserved {
        req: u32,
        code: String,
    },
    Release {
        code: String,
    },
    OpenFlow {
        req: u32,
        key: u32,
        /// Vers une console (`"console"`, avec `host_id` et `port`) ; absent : Kyber.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<To>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        host_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        port: Option<u16>,
        /// Vers Kyber : à quel porteur est ce flux ([`holder_ok`]) ; absent : la Station choisit.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        holder: Option<String>,
    },
    FlowOpen {
        flow: u64,
        client: String,
        key: u32,
        ip: IpAddr,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<To>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        host_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        port: Option<u16>,
        /// Vers Kyber : à quel porteur est ce flux ([`holder_ok`]) ; absent : la Station choisit.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        holder: Option<String>,
    },
    FlowAccept {
        flow: u64,
        /// Ce flux peut prendre la connexion directe : la Station seule le dit (docs/connexion-directe.md).
        #[serde(default, skip_serializing_if = "is_false")]
        direct: bool,
    },
    FlowRefuse {
        flow: u64,
        #[serde(default)]
        reason: String,
    },
    FlowReady {
        req: u32,
        flow: u64,
        /// [`Msg::FlowAccept`], tel que la Station l'a dit.
        #[serde(default, skip_serializing_if = "is_false")]
        direct: bool,
    },
    FlowRefused {
        req: u32,
        #[serde(default)]
        reason: String,
    },
    FlowClose {
        flow: u64,
    },
    ClientGone {
        client: String,
    },
    Station {
        online: bool,
    },
    Stats {
        #[serde(default)]
        rtt_station_ms: Option<u32>,
    },
    Status {
        req: u32,
        stations: Vec<String>,
    },
    Presence {
        req: u32,
        online: Vec<bool>,
    },
    Ping {
        n: u64,
    },
    Pong {
        n: u64,
    },
    /// En tête d'un flux ouvert par une app : le service voulu ; pour
    /// `console_tcp`, la console (`to`, `host_id`, `port`).
    Open {
        service: Service,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<To>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        host_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        port: Option<u16>,
        /// Vers Kyber : à quel porteur est ce flux ([`holder_ok`]) ; absent : la Station choisit.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        holder: Option<String>,
    },
    /// En tête d'un flux ouvert par le relais vers la Station.
    Stream(StreamHeader),
    /// En tête de la connexion des paquets (`kn-media/1`, ou deuxième flux du repli).
    Media {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        token: Option<String>,
    },
    /// Station → relais : un code de rattachement à un compte (« Compte
    /// KyberNow › Se connecter » dans Admin) ; `name` : le nom de l'ordinateur.
    AttachRequest {
        req: u32,
        #[serde(default)]
        name: String,
    },
    /// Relais → Station : le code, et la page de la console à ouvrir
    /// (`https://<relais>/compte/rattacher?code=…`), valable `expires` secondes.
    AttachCode {
        req: u32,
        code: String,
        url: String,
        expires: u64,
    },
    /// Station → relais : où en est le rattachement (à chaque connexion d'une
    /// Station rattachée) ; réponse `attached` ou `detached`.
    AttachStatus {
        req: u32,
    },
    Attached(Attached),
    /// Station → relais : rattacher la Station à une organisation avec un
    /// jeton d'enrôlement (installation silencieuse, docs/comptes.md,
    /// « Dans les installateurs ») ; `name` : le nom de l'ordinateur. Réponse
    /// `attached` (avec `req`), ou `error {req, code}` : `enroll_refused`
    /// (`message` : `unknown`, `expired`, `revoked`, `used_up`), `no_accounts`.
    Enroll {
        req: u32,
        token: String,
        #[serde(default)]
        name: String,
    },
    /// Station → relais : détachée dans Admin.
    Detach {},
    /// Relais → Station : détachée dans la console (ou plus rattachée, en
    /// réponse à `attach_status`).
    Detached {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        req: Option<u32>,
    },
    /// Station → relais : ses adresses d'Admin sur le réseau et « Admin à distance », quand ils changent.
    AdminStatus {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        admin_lan: Vec<String>,
        #[serde(default)]
        remote_admin: bool,
        /// Un certificat valable pour `<id>.<tls_zone>` (0.11.8).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        tls_ready: bool,
        /// Absent : une Station qui n'ouvre pas son écran dans un navigateur.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        screen: Option<ScreenStatus>,
    },
    /// Relais → Station, juste après `welcome` (0.11.8) : la zone dont le relais fait passer le TLS
    /// jusqu'à elle (`station.share.kybernow.app` : le navigateur l'ouvre par `<id>.<zone>`). Jamais
    /// envoyé par un relais d'avant, ni quand le passage est coupé (docs/relais.md, « Navigateur
    /// chiffré de bout en bout »).
    TlsZone {
        zone: String,
    },
    /// Station → relais : Admin vient d'être ouvert à distance par ce compte (son identifiant et son nom),
    /// pour le journal de la famille ou de l'équipe et l'e-mail aux propriétaires.
    AdminOpened {
        account: String,
        #[serde(default)]
        name: String,
    },
    /// Station → relais : ces sessions d'écran valent-elles encore ? Réponse
    /// `screen_renewed` (docs/ouvrir-dans-le-navigateur.md).
    ScreenRenew {
        req: u32,
        sessions: Vec<ScreenAsk>,
    },
    ScreenRenewed {
        req: u32,
        sessions: Vec<ScreenAnswer>,
    },
    /// Relais → Station : quelque chose a changé pour ce compte (tous sans
    /// `account`) : redemander tout de suite.
    ScreenCheck {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account: Option<String>,
    },
    /// Relais → bout qui l'a demandé (`hello.observe`) : l'adresse et le port
    /// qu'il lui voit, en QUIC seulement ; redit à chaque changement.
    Observed {
        ip: IpAddr,
        port: u16,
    },
    /// Relais → Station : un droit ou un compte a changé (tous sans `account`) :
    /// la connexion directe de ce compte se referme.
    /// `at` : l'heure du relais (secondes Unix) ; un jeton d'avant ne vaut plus
    /// pour elle.
    AccessCheck {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        account: Option<String>,
        #[serde(default)]
        at: i64,
    },
    /// App → Station, premier message de `kn-direct/1` : la recherche, et la
    /// preuve (base64) qu'elle en tient le secret, pour cette connexion TLS.
    DirectHello {
        id: String,
        proof: String,
    },
    DirectReady {},
    /// App → Station : ce palier de la charge d'essai, pour une image de ce débit.
    DirectLoad {
        step: u8,
        kbps: u32,
    },
    /// Station → app : le palier est fini, tant de paquets sont partis.
    DirectLoaded {
        step: u8,
        sent: u32,
    },
    /// App → Station : l'image prend le direct ; ce que ses premiers paquets
    /// attendent au plus de ceux du relais.
    DirectUse {
        hold_ms: u32,
    },
    /// Station → relais : qui a un droit sur cet ordinateur, pour donner une clé
    /// à quelqu'un qui n'est jamais venu. Réponse `people_list`.
    People {
        req: u32,
    },
    PeopleList {
        req: u32,
        people: Vec<PersonWithRight>,
        /// D'autres y ont un droit, que cette liste ne nomme pas (un accès donné à une équipe).
        #[serde(default)]
        partial: bool,
    },
    /// Station → relais : une session d'écran s'ouvre, pour le journal.
    ScreenOpened {
        id: String,
        account: String,
        browser: String,
    },
    /// Un type que cette version ne connaît pas : ignoré.
    #[serde(other)]
    Unknown,
}

impl Msg {
    pub fn error(req: Option<u32>, code: ErrorCode, message: impl Into<Option<String>>) -> Msg {
        Msg::Error(ErrorMsg { req, code, message: message.into() })
    }

    /// `open` vers Admin ou Kyber.
    pub fn open(service: Service) -> Msg {
        Msg::Open { service, to: None, host_id: None, port: None, holder: None }
    }

    /// `open` vers Kyber (`kyber_tcp`), pour ce porteur.
    pub fn open_kyber(holder: Option<String>) -> Msg {
        Msg::Open { service: Service::KyberTcp, to: None, host_id: None, port: None, holder }
    }

    /// `open` vers une console (`console_tcp`).
    pub fn open_console(target: &ConsoleTarget) -> Msg {
        let (to, host_id, port) = ConsoleTarget::fields(Some(target));
        Msg::Open { service: Service::ConsoleTcp, to, host_id, port, holder: None }
    }

    /// `open_flow` vers Kyber (`None`, pour ce porteur) ou une console.
    pub fn open_flow(req: u32, key: u32, target: Option<&ConsoleTarget>, holder: Option<String>) -> Msg {
        let (to, host_id, port) = ConsoleTarget::fields(target);
        Msg::OpenFlow { req, key, holder: holder.filter(|_| target.is_none()), to, host_id, port }
    }

    /// `open_flow` vers le tunnel de la Station lui-même (connexion directe).
    pub fn open_tunnel_flow(req: u32, key: u32) -> Msg {
        Msg::OpenFlow { req, key, holder: None, to: Some(To::Tunnel), host_id: None, port: None }
    }

    /// Le type, pour les journaux.
    pub fn kind(&self) -> &'static str {
        match self {
            Msg::Hello(_) => "hello",
            Msg::Welcome(_) => "welcome",
            Msg::Error(_) => "error",
            Msg::Reserve { .. } => "reserve",
            Msg::Reserved { .. } => "reserved",
            Msg::Release { .. } => "release",
            Msg::OpenFlow { .. } => "open_flow",
            Msg::FlowOpen { .. } => "flow_open",
            Msg::FlowAccept { .. } => "flow_accept",
            Msg::FlowRefuse { .. } => "flow_refuse",
            Msg::FlowReady { .. } => "flow_ready",
            Msg::FlowRefused { .. } => "flow_refused",
            Msg::FlowClose { .. } => "flow_close",
            Msg::ClientGone { .. } => "client_gone",
            Msg::Station { .. } => "station",
            Msg::Stats { .. } => "stats",
            Msg::Status { .. } => "status",
            Msg::Presence { .. } => "presence",
            Msg::Ping { .. } => "ping",
            Msg::Pong { .. } => "pong",
            Msg::Open { .. } => "open",
            Msg::Stream(_) => "stream",
            Msg::Media { .. } => "media",
            Msg::AttachRequest { .. } => "attach_request",
            Msg::AttachCode { .. } => "attach_code",
            Msg::AttachStatus { .. } => "attach_status",
            Msg::Attached(_) => "attached",
            Msg::Enroll { .. } => "enroll",
            Msg::Detach {} => "detach",
            Msg::Detached { .. } => "detached",
            Msg::AdminStatus { .. } => "admin_status",
            Msg::TlsZone { .. } => "tls_zone",
            Msg::AdminOpened { .. } => "admin_opened",
            Msg::ScreenRenew { .. } => "screen_renew",
            Msg::ScreenRenewed { .. } => "screen_renewed",
            Msg::ScreenCheck { .. } => "screen_check",
            Msg::ScreenOpened { .. } => "screen_opened",
            Msg::Observed { .. } => "observed",
            Msg::AccessCheck { .. } => "access_check",
            Msg::DirectHello { .. } => "direct_hello",
            Msg::DirectReady {} => "direct_ready",
            Msg::DirectLoad { .. } => "direct_load",
            Msg::DirectLoaded { .. } => "direct_loaded",
            Msg::DirectUse { .. } => "direct_use",
            Msg::People { .. } => "people",
            Msg::PeopleList { .. } => "people_list",
            Msg::Unknown => "unknown",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deux_personnes_du_meme_nom_se_distinguent() {
        let mut people: Vec<PersonWithRight> = [("acc_8iGy-SsUT", "Ana"), ("acc_8igyxxxx", " ANA."), ("acc_zzzz0000", "Léa"), ("acc_a", ""), ("acc_b", "")]
            .map(|(a, n)| PersonWithRight { account: a.into(), name: n.into() })
            .into();
        tell_apart(&mut people);
        let names: Vec<&str> = people.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Ana · 8IGYS", "ANA. · 8IGYX", "Léa", "", ""]);
        // Des lettres d'un autre alphabet, ou un accent à part, se lisent pareil ; d'autres noms, non.
        for (a, b) in [("Ana", "Аnа"), ("Nora", "Νοrа"), ("Léa", "Le\u{301}a"), ("Max", "Ｍａｘ"), ("Ilan", "llan"), ("Boris", "Воrіѕ"), ("ВОВА", "Вова")] {
            assert_eq!(read_as(a), read_as(b), "{a} {b}");
        }
        for (a, b) in [("Ana", "Anna"), ("Zoé", "Noé"), ("Саша", "Маша"), ("李", "王")] {
            assert_ne!(read_as(a), read_as(b), "{a} {b}");
        }
    }

    #[test]
    fn noms_du_contrat() {
        let m = Msg::open_flow(3, 1, None, None);
        assert_eq!(serde_json::to_string(&m).unwrap(), r#"{"t":"open_flow","req":3,"key":1}"#);
        let h = Msg::Stream(StreamHeader::new(StreamKind::AdminTls, "abcdefghijklmnop", "203.0.113.5".parse().unwrap(), None));
        assert_eq!(
            serde_json::to_string(&h).unwrap(),
            r#"{"t":"stream","v":1,"kind":"admin_tls","client":"abcdefghijklmnop","ip":"203.0.113.5","host":null}"#
        );
        let o = Msg::open(Service::KyberTcp);
        assert_eq!(serde_json::to_string(&o).unwrap(), r#"{"t":"open","service":"kyber_tcp"}"#);
        let e = Msg::error(Some(2), ErrorCode::TooMany, None);
        assert_eq!(serde_json::to_string(&e).unwrap(), r#"{"t":"error","req":2,"code":"too_many"}"#);
    }

    #[test]
    fn flux_vers_une_console() {
        let c = ConsoleTarget::new("C0151B2DAE08", 9296);
        let m = Msg::open_flow(4, 2, Some(&c), Some("p1".into()));
        assert_eq!(
            serde_json::to_string(&m).unwrap(),
            r#"{"t":"open_flow","req":4,"key":2,"to":"console","host_id":"C0151B2DAE08","port":9296}"#
        );
        let o = Msg::open_console(&ConsoleTarget::new("C0151B2DAE08", 9295));
        assert_eq!(
            serde_json::to_string(&o).unwrap(),
            r#"{"t":"open","service":"console_tcp","to":"console","host_id":"C0151B2DAE08","port":9295}"#
        );
        // `to: "console"` incomplet : refusé, jamais pris pour Kyber.
        assert_eq!(ConsoleTarget::from_fields(Some(To::Console), &None, Some(9296)), Err(()));
        assert_eq!(ConsoleTarget::from_fields(Some(To::Console), &Some("A".into()), Some(0)), Err(()));
        assert_eq!(ConsoleTarget::from_fields(None, &Some("A".into()), Some(9296)), Ok(None));
        assert_eq!(ConsoleTarget::from_fields(Some(To::Console), &Some("A".into()), Some(9296)), Ok(Some(ConsoleTarget::new("A", 9296))));
        // Un en-tête de flux vers une console, lu par la Station.
        let h: Msg = serde_json::from_str(
            r#"{"t":"stream","v":1,"kind":"console_tcp","client":"c","ip":"203.0.113.5","host":null,"to":"console","host_id":"A","port":9295}"#,
        )
        .unwrap();
        let Msg::Stream(h) = h else { panic!() };
        assert_eq!(h.console(), Some(ConsoleTarget::new("A", 9295)));
        assert_eq!(StreamHeader::console_tcp("c", "203.0.113.5".parse().unwrap(), &ConsoleTarget::new("A", 9295)), h);
        // Une app d'avant les consoles ouvre Kyber, sans champ de plus.
        let old: Msg = serde_json::from_str(r#"{"t":"open_flow","req":1,"key":1}"#).unwrap();
        assert!(matches!(old, Msg::OpenFlow { to: None, host_id: None, port: None, holder: None, .. }));
    }

    #[test]
    fn flux_d_un_porteur() {
        let m = Msg::open_flow(3, 1, None, Some("p1".into()));
        assert_eq!(serde_json::to_string(&m).unwrap(), r#"{"t":"open_flow","req":3,"key":1,"holder":"p1"}"#);
        let o = Msg::open_kyber(Some("p1".into()));
        assert_eq!(serde_json::to_string(&o).unwrap(), r#"{"t":"open","service":"kyber_tcp","holder":"p1"}"#);
        assert_eq!(Msg::open_kyber(None), Msg::open(Service::KyberTcp), "sans porteur, comme avant");
        assert!(holder_ok("0a-B_9") && holder_ok(&"a".repeat(64)));
        for bad in ["", "a b", "é", "a\n", &"a".repeat(65)] {
            assert!(!holder_ok(bad), "{bad:?}");
        }
    }

    #[test]
    fn type_et_champs_inconnus_ignores() {
        let m: Msg = serde_json::from_str(r#"{"t":"futur","x":1}"#).unwrap();
        assert_eq!(m, Msg::Unknown);
        let m: Msg = serde_json::from_str(r#"{"t":"ping","n":4,"plus":"tard"}"#).unwrap();
        assert_eq!(m, Msg::Ping { n: 4 });
        let e: Msg = serde_json::from_str(r#"{"t":"error","code":"nouveau"}"#).unwrap();
        assert!(matches!(e, Msg::Error(ErrorMsg { code: ErrorCode::Other, .. })));
    }

    #[test]
    fn rattachement() {
        let r = Msg::AttachRequest { req: 7, name: "PC du salon".into() };
        assert_eq!(serde_json::to_string(&r).unwrap(), r#"{"t":"attach_request","req":7,"name":"PC du salon"}"#);
        let c: Msg = serde_json::from_str(r#"{"t":"attach_code","req":7,"code":"abc","url":"https://share.test/compte/rattacher?code=abc","expires":900,"plus":1}"#).unwrap();
        assert!(matches!(c, Msg::AttachCode { req: 7, expires: 900, .. }));
        assert_eq!(serde_json::to_string(&Msg::Detach {}).unwrap(), r#"{"t":"detach"}"#);
        assert_eq!(serde_json::from_str::<Msg>(r#"{"t":"detach","pourquoi":"x"}"#).unwrap(), Msg::Detach {});
        assert_eq!(serde_json::to_string(&Msg::Detached { req: None }).unwrap(), r#"{"t":"detached"}"#);
        let e = Msg::Enroll { req: 3, token: "kne_x".into(), name: "GRAPH-01".into() };
        assert_eq!(serde_json::to_string(&e).unwrap(), r#"{"t":"enroll","req":3,"token":"kne_x","name":"GRAPH-01"}"#);
        let r: Msg = serde_json::from_str(r#"{"t":"error","req":3,"code":"enroll_refused","message":"expired"}"#).unwrap();
        assert!(matches!(r, Msg::Error(ErrorMsg { code: ErrorCode::EnrollRefused, .. })));
        let key = PublicKey::from_raw(&[1u8; 32]).unwrap();
        let a = Msg::Attached(Attached {
            req: None,
            relay: "share.test".into(),
            account: "acc_1".into(),
            owner: AttachOwner { kind: "person".into(), id: "acc_1".into(), name: "Léa".into(), email: Some("lea@exemple.fr".into()) },
            keys: vec![key.clone()],
        });
        let text = serde_json::to_string(&a).unwrap();
        assert!(text.starts_with(r#"{"t":"attached","relay":"share.test","account":"acc_1","owner":{"kind":"person""#), "{text}");
        assert_eq!(serde_json::from_str::<Msg>(&text).unwrap(), a);
        // Une Station d'avant les comptes ignore ces messages.
        let e: Msg = serde_json::from_str(r#"{"t":"error","req":7,"code":"no_accounts"}"#).unwrap();
        assert!(matches!(e, Msg::Error(ErrorMsg { code: ErrorCode::NoAccounts, .. })));
    }

    #[test]
    fn enrolement() {
        let e = Msg::Enroll { req: 3, token: "kne_abc".into(), name: "GRAPH-01".into() };
        assert_eq!(serde_json::to_string(&e).unwrap(), r#"{"t":"enroll","req":3,"token":"kne_abc","name":"GRAPH-01"}"#);
        assert_eq!(serde_json::from_str::<Msg>(r#"{"t":"enroll","req":3,"token":"kne_abc"}"#).unwrap(), Msg::Enroll { req: 3, token: "kne_abc".into(), name: String::new() });
        let r: Msg = serde_json::from_str(r#"{"t":"error","req":3,"code":"enroll_refused","message":"expired"}"#).unwrap();
        assert_eq!(r, Msg::error(Some(3), ErrorCode::EnrollRefused, Some("expired".into())));
        assert_eq!(ErrorCode::EnrollRefused.as_str(), "enroll_refused");
        // La réponse est un `attached` qui porte `req`.
        let a: Msg = serde_json::from_str(
            r#"{"t":"attached","req":3,"relay":"share.test","account":"acc_1","owner":{"kind":"organization","id":"org_1","name":"Les Lignes Claires"},"keys":[]}"#,
        )
        .unwrap();
        assert!(matches!(a, Msg::Attached(Attached { req: Some(3), .. })));
    }

    #[test]
    fn hello_de_la_station_et_de_l_app() {
        let h: Msg = serde_json::from_str(
            r#"{"t":"hello","v":1,"role":"station","admin_fp":"sha256:aa","sig":"c2ln","codes":["123456"],"version":"0.8.0"}"#,
        )
        .unwrap();
        let Msg::Hello(h) = h else { panic!() };
        assert_eq!(h.role, Role::Station);
        assert_eq!(h.codes, vec!["123456".to_string()]);
        let c = Msg::Hello(Hello {
            v: 1,
            role: Role::Client,
            station: Some("s".into()),
            token: Some("t".into()),
            admin_fp: None,
            sig: None,
            codes: vec![],
            version: None,
            admin_lan: vec![],
            remote_admin: false,
            browser_tls: false,
            tls_ready: false,
            device: None,
            share_code: None,
            observe: false,
        });
        assert_eq!(serde_json::to_string(&c).unwrap(), r#"{"t":"hello","v":1,"role":"client","station":"s","token":"t"}"#);
        // Un relais d'avant lit les refus nouveaux comme `other`.
        let e: ErrorCode = serde_json::from_str(r#""approval_pending""#).unwrap();
        assert_eq!(e, ErrorCode::ApprovalPending);
        assert_eq!(serde_json::from_str::<ErrorCode>(r#""inconnu""#).unwrap(), ErrorCode::Other);
    }
}
