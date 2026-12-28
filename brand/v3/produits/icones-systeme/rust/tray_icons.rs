// Produit par brand/v3/tools/generer.mjs depuis brand/v3/source : ne pas retoucher à la main.
//
// Les icônes près de l'horloge pour le code Rust (Windows, Linux) : le masque de
// chaque taille (PNG blanc et transparent, à teinter en noir ou en blanc selon la
// barre) et son tracé (règle pair-impair). À placer à côté du dossier `masques/`.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Product { Station, Link }

/// L'état montré. S'ils se cumulent, l'ordre de priorité est : attention,
/// enregistrement, prêté, session, mise à jour, repos ([`State::pick`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum State { Idle, Session, Lent, Recording, Update, Attention, Stopped }

impl State {
    pub const ALL: [State; 7] = [State::Idle, State::Session, State::Lent, State::Recording, State::Update, State::Attention, State::Stopped];

    /// Le seul état à montrer parmi ceux qui sont vrais.
    pub fn pick(active: &[State]) -> State {
        [State::Stopped, State::Attention, State::Recording, State::Lent, State::Session, State::Update].into_iter().find(|s| active.contains(s)).unwrap_or(State::Idle)
    }
}

/// Les tailles tracées au pixel.
pub const SIZES: [u32; 5] = [16, 18, 20, 24, 32];

/// La taille tracée dont `px` est un multiple exact (40 = 2 × 20, 48 = 2 × 24, 64 = 2 × 32) : à agrandir
/// sans lissage. Sinon la plus grande qui tient, à centrer : jamais d'étirement, qui rendrait le trait flou.
pub fn drawn_size(px: u32) -> u32 {
    SIZES.into_iter().rev().find(|s| px % s == 0).or_else(|| SIZES.into_iter().rev().find(|s| *s <= px)).unwrap_or(SIZES[0])
}

/// Le masque PNG d'une taille tracée (`SIZES`).
pub fn mask(product: Product, state: State, size: u32) -> Option<&'static [u8]> {
    Some(match (product, state, size) {
        (Product::Station, State::Idle, 16) => include_bytes!("masques/station-idle-16.png"),
        (Product::Station, State::Idle, 18) => include_bytes!("masques/station-idle-18.png"),
        (Product::Station, State::Idle, 20) => include_bytes!("masques/station-idle-20.png"),
        (Product::Station, State::Idle, 24) => include_bytes!("masques/station-idle-24.png"),
        (Product::Station, State::Idle, 32) => include_bytes!("masques/station-idle-32.png"),
        (Product::Station, State::Session, 16) => include_bytes!("masques/station-session-16.png"),
        (Product::Station, State::Session, 18) => include_bytes!("masques/station-session-18.png"),
        (Product::Station, State::Session, 20) => include_bytes!("masques/station-session-20.png"),
        (Product::Station, State::Session, 24) => include_bytes!("masques/station-session-24.png"),
        (Product::Station, State::Session, 32) => include_bytes!("masques/station-session-32.png"),
        (Product::Station, State::Lent, 16) => include_bytes!("masques/station-lent-16.png"),
        (Product::Station, State::Lent, 18) => include_bytes!("masques/station-lent-18.png"),
        (Product::Station, State::Lent, 20) => include_bytes!("masques/station-lent-20.png"),
        (Product::Station, State::Lent, 24) => include_bytes!("masques/station-lent-24.png"),
        (Product::Station, State::Lent, 32) => include_bytes!("masques/station-lent-32.png"),
        (Product::Station, State::Recording, 16) => include_bytes!("masques/station-recording-16.png"),
        (Product::Station, State::Recording, 18) => include_bytes!("masques/station-recording-18.png"),
        (Product::Station, State::Recording, 20) => include_bytes!("masques/station-recording-20.png"),
        (Product::Station, State::Recording, 24) => include_bytes!("masques/station-recording-24.png"),
        (Product::Station, State::Recording, 32) => include_bytes!("masques/station-recording-32.png"),
        (Product::Station, State::Update, 16) => include_bytes!("masques/station-update-16.png"),
        (Product::Station, State::Update, 18) => include_bytes!("masques/station-update-18.png"),
        (Product::Station, State::Update, 20) => include_bytes!("masques/station-update-20.png"),
        (Product::Station, State::Update, 24) => include_bytes!("masques/station-update-24.png"),
        (Product::Station, State::Update, 32) => include_bytes!("masques/station-update-32.png"),
        (Product::Station, State::Attention, 16) => include_bytes!("masques/station-attention-16.png"),
        (Product::Station, State::Attention, 18) => include_bytes!("masques/station-attention-18.png"),
        (Product::Station, State::Attention, 20) => include_bytes!("masques/station-attention-20.png"),
        (Product::Station, State::Attention, 24) => include_bytes!("masques/station-attention-24.png"),
        (Product::Station, State::Attention, 32) => include_bytes!("masques/station-attention-32.png"),
        (Product::Station, State::Stopped, 16) => include_bytes!("masques/station-stopped-16.png"),
        (Product::Station, State::Stopped, 18) => include_bytes!("masques/station-stopped-18.png"),
        (Product::Station, State::Stopped, 20) => include_bytes!("masques/station-stopped-20.png"),
        (Product::Station, State::Stopped, 24) => include_bytes!("masques/station-stopped-24.png"),
        (Product::Station, State::Stopped, 32) => include_bytes!("masques/station-stopped-32.png"),
        (Product::Link, State::Idle, 16) => include_bytes!("masques/link-idle-16.png"),
        (Product::Link, State::Idle, 18) => include_bytes!("masques/link-idle-18.png"),
        (Product::Link, State::Idle, 20) => include_bytes!("masques/link-idle-20.png"),
        (Product::Link, State::Idle, 24) => include_bytes!("masques/link-idle-24.png"),
        (Product::Link, State::Idle, 32) => include_bytes!("masques/link-idle-32.png"),
        (Product::Link, State::Session, 16) => include_bytes!("masques/link-session-16.png"),
        (Product::Link, State::Session, 18) => include_bytes!("masques/link-session-18.png"),
        (Product::Link, State::Session, 20) => include_bytes!("masques/link-session-20.png"),
        (Product::Link, State::Session, 24) => include_bytes!("masques/link-session-24.png"),
        (Product::Link, State::Session, 32) => include_bytes!("masques/link-session-32.png"),
        (Product::Link, State::Lent, 16) => include_bytes!("masques/link-lent-16.png"),
        (Product::Link, State::Lent, 18) => include_bytes!("masques/link-lent-18.png"),
        (Product::Link, State::Lent, 20) => include_bytes!("masques/link-lent-20.png"),
        (Product::Link, State::Lent, 24) => include_bytes!("masques/link-lent-24.png"),
        (Product::Link, State::Lent, 32) => include_bytes!("masques/link-lent-32.png"),
        (Product::Link, State::Recording, 16) => include_bytes!("masques/link-recording-16.png"),
        (Product::Link, State::Recording, 18) => include_bytes!("masques/link-recording-18.png"),
        (Product::Link, State::Recording, 20) => include_bytes!("masques/link-recording-20.png"),
        (Product::Link, State::Recording, 24) => include_bytes!("masques/link-recording-24.png"),
        (Product::Link, State::Recording, 32) => include_bytes!("masques/link-recording-32.png"),
        (Product::Link, State::Update, 16) => include_bytes!("masques/link-update-16.png"),
        (Product::Link, State::Update, 18) => include_bytes!("masques/link-update-18.png"),
        (Product::Link, State::Update, 20) => include_bytes!("masques/link-update-20.png"),
        (Product::Link, State::Update, 24) => include_bytes!("masques/link-update-24.png"),
        (Product::Link, State::Update, 32) => include_bytes!("masques/link-update-32.png"),
        (Product::Link, State::Attention, 16) => include_bytes!("masques/link-attention-16.png"),
        (Product::Link, State::Attention, 18) => include_bytes!("masques/link-attention-18.png"),
        (Product::Link, State::Attention, 20) => include_bytes!("masques/link-attention-20.png"),
        (Product::Link, State::Attention, 24) => include_bytes!("masques/link-attention-24.png"),
        (Product::Link, State::Attention, 32) => include_bytes!("masques/link-attention-32.png"),
        (Product::Link, State::Stopped, 16) => include_bytes!("masques/link-stopped-16.png"),
        (Product::Link, State::Stopped, 18) => include_bytes!("masques/link-stopped-18.png"),
        (Product::Link, State::Stopped, 20) => include_bytes!("masques/link-stopped-20.png"),
        (Product::Link, State::Stopped, 24) => include_bytes!("masques/link-stopped-24.png"),
        (Product::Link, State::Stopped, 32) => include_bytes!("masques/link-stopped-32.png"),
        _ => return None,
    })
}

/// Le tracé d'une taille tracée, sur sa grille.
pub fn path(product: Product, state: State, size: u32) -> Option<&'static str> {
    Some(match (product, state, size) {
        (Product::Station, State::Idle, 16) => "M3 1L14 1L1 14L1 3C1 1.895 1.895 1 3 1ZM13 15L3 15L15 3L15 13C15 14.105 14.105 15 13 15ZM13 14L5.5 14L14 5.5L14 13C14 13.552 13.552 14 13 14Z",
        (Product::Station, State::Idle, 18) => "M3 1L16 1L1 16L1 3C1 1.895 1.895 1 3 1ZM15 17L3 17L17 3L17 15C17 16.105 16.105 17 15 17ZM15 16L5.5 16L16 5.5L16 15C16 15.552 15.552 16 15 16Z",
        (Product::Station, State::Idle, 20) => "M4 1L18 1L1 18L1 4C1 2.343 2.343 1 4 1ZM16 19L3 19L19 3L19 16C19 17.657 17.657 19 16 19ZM16 18L5.5 18L18 5.5L18 16C18 17.105 17.105 18 16 18Z",
        (Product::Station, State::Idle, 24) => "M5 2L21 2L2 21L2 5C2 3.343 3.343 2 5 2ZM19 22L4 22L22 4L22 19C22 20.657 20.657 22 19 22ZM19 21L6.5 21L21 6.5L21 19C21 20.105 20.105 21 19 21Z",
        (Product::Station, State::Idle, 32) => "M6 2L29 2L2 29L2 6C2 3.791 3.791 2 6 2ZM26 30L4 30L30 4L30 26C30 28.209 28.209 30 26 30ZM26 28L9 28L28 9L28 26C28 27.105 27.105 28 26 28Z",
        (Product::Station, State::Session, 16) => "M3 1L14 1L1 14L1 3C1 1.895 1.895 1 3 1ZM15 3L15 8L8 15L3 15Z",
        (Product::Station, State::Session, 18) => "M3 1L16 1L1 16L1 3C1 1.895 1.895 1 3 1ZM17 3L17 8L8 17L3 17Z",
        (Product::Station, State::Session, 20) => "M4 1L18 1L1 18L1 4C1 2.343 2.343 1 4 1ZM19 4L19 10L10 19L4 19Z",
        (Product::Station, State::Session, 24) => "M5 2L21 2L2 21L2 5C2 3.343 3.343 2 5 2ZM22 5L22 12L12 22L5 22Z",
        (Product::Station, State::Session, 32) => "M6 2L29 2L2 29L2 6C2 3.791 3.791 2 6 2ZM30 5L30 15L15 30L5 30Z",
        (Product::Station, State::Lent, 16) => "M3 1L12 1L1 12L1 3C1 1.895 1.895 1 3 1ZM10 8.7C10 8.313 10.313 8 10.7 8L12.3 8C12.687 8 13 8.313 13 8.7L13 10.3C13 10.687 12.687 11 12.3 11L10.7 11C10.313 11 10 10.687 10 10.3ZM8 15C8 13.343 9.343 12 11 12L12 12C13.657 12 15 13.343 15 15L15 15L8 15Z",
        (Product::Station, State::Lent, 18) => "M3 1L14 1L1 14L1 3C1 1.895 1.895 1 3 1ZM11 11C11 9.895 11.895 9 13 9L13 9C14.105 9 15 9.895 15 11L15 11C15 12.105 14.105 13 13 13L13 13C11.895 13 11 12.105 11 11ZM9 17C9 15.343 10.343 14 12 14L14 14C15.657 14 17 15.343 17 17L17 17L9 17Z",
        (Product::Station, State::Lent, 20) => "M4 1L16 1L1 16L1 4C1 2.343 2.343 1 4 1ZM13 13C13 11.895 13.895 11 15 11L15 11C16.105 11 17 11.895 17 13L17 13C17 14.105 16.105 15 15 15L15 15C13.895 15 13 14.105 13 13ZM11 19C11 17.343 12.343 16 14 16L16 16C17.657 16 19 17.343 19 19L19 19L11 19Z",
        (Product::Station, State::Lent, 24) => "M5 2L18 2L2 18L2 5C2 3.343 3.343 2 5 2ZM15 14C15 12.895 15.895 12 17 12L17 12C18.105 12 19 12.895 19 14L19 14C19 15.105 18.105 16 17 16L17 16C15.895 16 15 15.105 15 14ZM12 22C12 19.239 14.239 17 17 17L17 17C19.761 17 22 19.239 22 22L22 22L12 22Z",
        (Product::Station, State::Lent, 32) => "M6 2L26 2L2 26L2 6C2 3.791 3.791 2 6 2ZM20 19C20 17.343 21.343 16 23 16L23 16C24.657 16 26 17.343 26 19L26 19C26 20.657 24.657 22 23 22L23 22C21.343 22 20 20.657 20 19ZM16 30C16 26.686 18.686 24 22 24L24 24C27.314 24 30 26.686 30 30L30 30L16 30Z",
        (Product::Station, State::Recording, 16) => "M3 1L12 1L1 12L1 3C1 1.895 1.895 1 3 1ZM8 11.5C8 9.567 9.567 8 11.5 8C13.433 8 15 9.567 15 11.5C15 13.433 13.433 15 11.5 15C9.567 15 8 13.433 8 11.5Z",
        (Product::Station, State::Recording, 18) => "M3 1L14 1L1 14L1 3C1 1.895 1.895 1 3 1ZM9 13C9 10.791 10.791 9 13 9C15.209 9 17 10.791 17 13C17 15.209 15.209 17 13 17C10.791 17 9 15.209 9 13Z",
        (Product::Station, State::Recording, 20) => "M4 1L16 1L1 16L1 4C1 2.343 2.343 1 4 1ZM11 15C11 12.791 12.791 11 15 11C17.209 11 19 12.791 19 15C19 17.209 17.209 19 15 19C12.791 19 11 17.209 11 15Z",
        (Product::Station, State::Recording, 24) => "M5 2L18 2L2 18L2 5C2 3.343 3.343 2 5 2ZM12 17C12 14.239 14.239 12 17 12C19.761 12 22 14.239 22 17C22 19.761 19.761 22 17 22C14.239 22 12 19.761 12 17Z",
        (Product::Station, State::Recording, 32) => "M6 2L26 2L2 26L2 6C2 3.791 3.791 2 6 2ZM16 23C16 19.134 19.134 16 23 16C26.866 16 30 19.134 30 23C30 26.866 26.866 30 23 30C19.134 30 16 26.866 16 23Z",
        (Product::Station, State::Update, 16) => "M3 1L12 1L1 12L1 3C1 1.895 1.895 1 3 1ZM10 8L13 8L13 11L15 11L11.5 15L8 11L10 11Z",
        (Product::Station, State::Update, 18) => "M3 1L14 1L1 14L1 3C1 1.895 1.895 1 3 1ZM11 9L15 9L15 12.5L17 12.5L13 17L9 12.5L11 12.5Z",
        (Product::Station, State::Update, 20) => "M4 1L16 1L1 16L1 4C1 2.343 2.343 1 4 1ZM13 11L17 11L17 14.5L19 14.5L15 19L11 14.5L13 14.5Z",
        (Product::Station, State::Update, 24) => "M5 2L18 2L2 18L2 5C2 3.343 3.343 2 5 2ZM15 12L19 12L19 16.5L22 16.5L17 22L12 16.5L15 16.5Z",
        (Product::Station, State::Update, 32) => "M6 2L26 2L2 26L2 6C2 3.791 3.791 2 6 2ZM20 16L26 16L26 22.5L30 22.5L23 30L16 22.5L20 22.5Z",
        (Product::Station, State::Attention, 16) => "M3 1L12 1L1 12L1 3C1 1.895 1.895 1 3 1ZM11 8L13 8L13 12L11 12ZM11 13L13 13L13 15L11 15Z",
        (Product::Station, State::Attention, 18) => "M3 1L14 1L1 14L1 3C1 1.895 1.895 1 3 1ZM12 9L14 9L14 14L12 14ZM12 15L14 15L14 17L12 17Z",
        (Product::Station, State::Attention, 20) => "M4 1L16 1L1 16L1 4C1 2.343 2.343 1 4 1ZM14 11L16 11L16 16L14 16ZM14 17L16 17L16 19L14 19Z",
        (Product::Station, State::Attention, 24) => "M5 2L18 2L2 18L2 5C2 3.343 3.343 2 5 2ZM15 12L18 12L18 17L15 17ZM15 19L18 19L18 22L15 22Z",
        (Product::Station, State::Attention, 32) => "M6 2L26 2L2 26L2 6C2 3.791 3.791 2 6 2ZM21 16L25 16L25 24L21 24ZM21 26L25 26L25 30L21 30Z",
        (Product::Station, State::Stopped, 16) => "M3 1L14 1L1 14L1 3C1 1.895 1.895 1 3 1ZM3 2L11.5 2L2 11.5L2 3C2 2.448 2.448 2 3 2Z",
        (Product::Station, State::Stopped, 18) => "M3 1L16 1L1 16L1 3C1 1.895 1.895 1 3 1ZM3 2L13.5 2L2 13.5L2 3C2 2.448 2.448 2 3 2Z",
        (Product::Station, State::Stopped, 20) => "M4 1L18 1L1 18L1 4C1 2.343 2.343 1 4 1ZM4 2L15.5 2L2 15.5L2 4C2 2.895 2.895 2 4 2Z",
        (Product::Station, State::Stopped, 24) => "M5 2L21 2L2 21L2 5C2 3.343 3.343 2 5 2ZM5 3L18.5 3L3 18.5L3 5C3 3.895 3.895 3 5 3Z",
        (Product::Station, State::Stopped, 32) => "M6 2L29 2L2 29L2 6C2 3.791 3.791 2 6 2ZM6 4L24 4L4 24L4 6C4 4.895 4.895 4 6 4Z",
        (Product::Link, State::Idle, 16) => "M13 15L2 15L15 2L15 13C15 14.105 14.105 15 13 15ZM3 1L13 1L1 13L1 3C1 1.895 1.895 1 3 1ZM3 2L10.5 2L2 10.5L2 3C2 2.448 2.448 2 3 2Z",
        (Product::Link, State::Idle, 18) => "M15 17L2 17L17 2L17 15C17 16.105 16.105 17 15 17ZM3 1L15 1L1 15L1 3C1 1.895 1.895 1 3 1ZM3 2L12.5 2L2 12.5L2 3C2 2.448 2.448 2 3 2Z",
        (Product::Link, State::Idle, 20) => "M16 19L2 19L19 2L19 16C19 17.657 17.657 19 16 19ZM4 1L17 1L1 17L1 4C1 2.343 2.343 1 4 1ZM4 2L14.5 2L2 14.5L2 4C2 2.895 2.895 2 4 2Z",
        (Product::Link, State::Idle, 24) => "M19 22L3 22L22 3L22 19C22 20.657 20.657 22 19 22ZM5 2L20 2L2 20L2 5C2 3.343 3.343 2 5 2ZM5 3L17.5 3L3 17.5L3 5C3 3.895 3.895 3 5 3Z",
        (Product::Link, State::Idle, 32) => "M26 30L3 30L30 3L30 26C30 28.209 28.209 30 26 30ZM6 2L28 2L2 28L2 6C2 3.791 3.791 2 6 2ZM6 4L23 4L4 23L4 6C4 4.895 4.895 4 6 4Z",
        (Product::Link, State::Session, 16) => "M13 15L2 15L15 2L15 13C15 14.105 14.105 15 13 15ZM1 13L1 8L8 1L13 1Z",
        (Product::Link, State::Session, 18) => "M15 17L2 17L17 2L17 15C17 16.105 16.105 17 15 17ZM1 15L1 10L10 1L15 1Z",
        (Product::Link, State::Session, 20) => "M16 19L2 19L19 2L19 16C19 17.657 17.657 19 16 19ZM1 16L1 10L10 1L16 1Z",
        (Product::Link, State::Session, 24) => "M19 22L3 22L22 3L22 19C22 20.657 20.657 22 19 22ZM2 19L2 12L12 2L19 2Z",
        (Product::Link, State::Session, 32) => "M26 30L3 30L30 3L30 26C30 28.209 28.209 30 26 30ZM2 27L2 17L17 2L27 2Z",
        (Product::Link, State::Lent, 16) => "M13 15L4 15L15 4L15 13C15 14.105 14.105 15 13 15ZM3 1.7C3 1.313 3.313 1 3.7 1L5.3 1C5.687 1 6 1.313 6 1.7L6 3.3C6 3.687 5.687 4 5.3 4L3.7 4C3.313 4 3 3.687 3 3.3ZM1 8C1 6.343 2.343 5 4 5L5 5C6.657 5 8 6.343 8 8L8 8L1 8Z",
        (Product::Link, State::Lent, 18) => "M15 17L4 17L17 4L17 15C17 16.105 16.105 17 15 17ZM3 3C3 1.895 3.895 1 5 1L5 1C6.105 1 7 1.895 7 3L7 3C7 4.105 6.105 5 5 5L5 5C3.895 5 3 4.105 3 3ZM1 9C1 7.343 2.343 6 4 6L6 6C7.657 6 9 7.343 9 9L9 9L1 9Z",
        (Product::Link, State::Lent, 20) => "M16 19L4 19L19 4L19 16C19 17.657 17.657 19 16 19ZM3 3C3 1.895 3.895 1 5 1L5 1C6.105 1 7 1.895 7 3L7 3C7 4.105 6.105 5 5 5L5 5C3.895 5 3 4.105 3 3ZM1 9C1 7.343 2.343 6 4 6L6 6C7.657 6 9 7.343 9 9L9 9L1 9Z",
        (Product::Link, State::Lent, 24) => "M19 22L6 22L22 6L22 19C22 20.657 20.657 22 19 22ZM5 4C5 2.895 5.895 2 7 2L7 2C8.105 2 9 2.895 9 4L9 4C9 5.105 8.105 6 7 6L7 6C5.895 6 5 5.105 5 4ZM2 12C2 9.239 4.239 7 7 7L7 7C9.761 7 12 9.239 12 12L12 12L2 12Z",
        (Product::Link, State::Lent, 32) => "M26 30L6 30L30 6L30 26C30 28.209 28.209 30 26 30ZM6 5C6 3.343 7.343 2 9 2L9 2C10.657 2 12 3.343 12 5L12 5C12 6.657 10.657 8 9 8L9 8C7.343 8 6 6.657 6 5ZM2 16C2 12.686 4.686 10 8 10L10 10C13.314 10 16 12.686 16 16L16 16L2 16Z",
        (Product::Link, State::Recording, 16) => "M13 15L4 15L15 4L15 13C15 14.105 14.105 15 13 15ZM1 4.5C1 2.567 2.567 1 4.5 1C6.433 1 8 2.567 8 4.5C8 6.433 6.433 8 4.5 8C2.567 8 1 6.433 1 4.5Z",
        (Product::Link, State::Recording, 18) => "M15 17L4 17L17 4L17 15C17 16.105 16.105 17 15 17ZM1 5C1 2.791 2.791 1 5 1C7.209 1 9 2.791 9 5C9 7.209 7.209 9 5 9C2.791 9 1 7.209 1 5Z",
        (Product::Link, State::Recording, 20) => "M16 19L4 19L19 4L19 16C19 17.657 17.657 19 16 19ZM1 5C1 2.791 2.791 1 5 1C7.209 1 9 2.791 9 5C9 7.209 7.209 9 5 9C2.791 9 1 7.209 1 5Z",
        (Product::Link, State::Recording, 24) => "M19 22L6 22L22 6L22 19C22 20.657 20.657 22 19 22ZM2 7C2 4.239 4.239 2 7 2C9.761 2 12 4.239 12 7C12 9.761 9.761 12 7 12C4.239 12 2 9.761 2 7Z",
        (Product::Link, State::Recording, 32) => "M26 30L6 30L30 6L30 26C30 28.209 28.209 30 26 30ZM2 9C2 5.134 5.134 2 9 2C12.866 2 16 5.134 16 9C16 12.866 12.866 16 9 16C5.134 16 2 12.866 2 9Z",
        (Product::Link, State::Update, 16) => "M13 15L4 15L15 4L15 13C15 14.105 14.105 15 13 15ZM3 1L6 1L6 4L8 4L4.5 8L1 4L3 4Z",
        (Product::Link, State::Update, 18) => "M15 17L4 17L17 4L17 15C17 16.105 16.105 17 15 17ZM3 1L7 1L7 4.5L9 4.5L5 9L1 4.5L3 4.5Z",
        (Product::Link, State::Update, 20) => "M16 19L4 19L19 4L19 16C19 17.657 17.657 19 16 19ZM3 1L7 1L7 4.5L9 4.5L5 9L1 4.5L3 4.5Z",
        (Product::Link, State::Update, 24) => "M19 22L6 22L22 6L22 19C22 20.657 20.657 22 19 22ZM5 2L9 2L9 6.5L12 6.5L7 12L2 6.5L5 6.5Z",
        (Product::Link, State::Update, 32) => "M26 30L6 30L30 6L30 26C30 28.209 28.209 30 26 30ZM6 2L12 2L12 8.5L16 8.5L9 16L2 8.5L6 8.5Z",
        (Product::Link, State::Attention, 16) => "M13 15L4 15L15 4L15 13C15 14.105 14.105 15 13 15ZM3 1L5 1L5 5L3 5ZM3 6L5 6L5 8L3 8Z",
        (Product::Link, State::Attention, 18) => "M15 17L4 17L17 4L17 15C17 16.105 16.105 17 15 17ZM4 1L6 1L6 6L4 6ZM4 7L6 7L6 9L4 9Z",
        (Product::Link, State::Attention, 20) => "M16 19L4 19L19 4L19 16C19 17.657 17.657 19 16 19ZM4 1L6 1L6 6L4 6ZM4 7L6 7L6 9L4 9Z",
        (Product::Link, State::Attention, 24) => "M19 22L6 22L22 6L22 19C22 20.657 20.657 22 19 22ZM5 2L8 2L8 7L5 7ZM5 9L8 9L8 12L5 12Z",
        (Product::Link, State::Attention, 32) => "M26 30L6 30L30 6L30 26C30 28.209 28.209 30 26 30ZM7 2L11 2L11 10L7 10ZM7 12L11 12L11 16L7 16Z",
        (Product::Link, State::Stopped, 16) => "M13 15L2 15L15 2L15 13C15 14.105 14.105 15 13 15ZM13 14L4.5 14L14 4.5L14 13C14 13.552 13.552 14 13 14Z",
        (Product::Link, State::Stopped, 18) => "M15 17L2 17L17 2L17 15C17 16.105 16.105 17 15 17ZM15 16L4.5 16L16 4.5L16 15C16 15.552 15.552 16 15 16Z",
        (Product::Link, State::Stopped, 20) => "M16 19L2 19L19 2L19 16C19 17.657 17.657 19 16 19ZM16 18L4.5 18L18 4.5L18 16C18 17.105 17.105 18 16 18Z",
        (Product::Link, State::Stopped, 24) => "M19 22L3 22L22 3L22 19C22 20.657 20.657 22 19 22ZM19 21L5.5 21L21 5.5L21 19C21 20.105 20.105 21 19 21Z",
        (Product::Link, State::Stopped, 32) => "M26 30L3 30L30 3L30 26C30 28.209 28.209 30 26 30ZM26 28L8 28L28 8L28 26C28 27.105 27.105 28 26 28Z",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tout_est_la() {
        for product in [Product::Station, Product::Link] {
            for state in State::ALL {
                for size in SIZES {
                    assert!(mask(product, state, size).is_some_and(|m| m.starts_with(b"\x89PNG")));
                    assert!(path(product, state, size).is_some_and(|p| p.starts_with('M')));
                }
            }
        }
        assert_eq!([16, 28, 40, 48, 64].map(drawn_size), [16, 24, 20, 24, 32]);
        assert_eq!(State::pick(&[State::Session, State::Recording]), State::Recording);
        assert_eq!(State::pick(&[]), State::Idle);
    }
}
