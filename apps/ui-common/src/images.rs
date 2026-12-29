//! Les images de la charte que les feuilles de style et les écrans nomment (`img/p-spectre-nuit.webp`), dans le binaire, en
//! PNG : ni Linux ni LG ne lisent le WebP.

use tiny_skia::Pixmap;

macro_rules! images {
    ($($n:literal)*) => { &[$(($n, include_bytes!(concat!("../../../brand/v3/produits/plongee/images-png/", $n, ".png")) as &[u8])),*] };
}

const BRAND: &[(&str, &[u8])] = images!(
    "d-eteint-jour"
    "d-eteint-nuit"
    "d-glacier-jour"
    "d-glacier-nuit"
    "d-spectre-jour"
    "d-spectre-nuit"
    "g-jour"
    "g-nuit"
    "p-eteint-jour"
    "p-eteint-nuit"
    "p-glacier-jour"
    "p-glacier-nuit"
    "p-spectre-jour"
    "p-spectre-nuit"
);

/// Une image de la charte, par le nom que lui donnent les maquettes.
pub fn brand(name: &str) -> Option<Pixmap> {
    let n = name.trim_start_matches("img/").split('.').next()?;
    Pixmap::decode_png(BRAND.iter().find(|b| b.0 == n)?.1).ok()
}

/// À appeler au démarrage, sur le fil de l'interface : la charte d'abord, puis ce que l'app sait lire.
pub fn install(other: impl Fn(&str) -> Option<Pixmap> + 'static) {
    crate::cristal::set_loader(move |n| brand(n).or_else(|| other(n)));
}

/// Dans une app : la charte d'abord ; le reste se lit et se décode sur d'autres fils, sans jamais arrêter l'interface.
pub fn install_reader(r: crate::cristal::Reader) {
    crate::cristal::set_loader(brand);
    crate::cristal::set_reader(r);
}

/// Les octets d'un PNG tels quels, alpha non prémultiplié : ce que veulent les textures du bloc.
pub fn straight(png: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut d = png::Decoder::new(std::io::Cursor::new(png));
    d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut r = d.read_info().ok()?;
    let mut b = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut b).ok()?;
    b.truncate(i.buffer_size());
    let px = match i.color_type { png::ColorType::GrayscaleAlpha => b.chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(), _ => b };
    Some((i.width, i.height, px))
}

/// Les textures du bloc, par le nom que leur donne `kybernow_block::gl::Engine::missing` : le bloc vivant (960 points, 480 sur
/// un appareil modeste), et le bloc en images quand la carte graphique ne suit pas.
pub fn texture(name: &str) -> Option<&'static [u8]> {
    macro_rules! files {
        ($($n:literal)*) => { [$(($n, include_bytes!(concat!("../../../brand/v3/produits/", $n, ".png")) as &[u8])),*] };
    }
    static LIVE: [(&str, &[u8]); 18] = files!(
        "plongee/textures/960/carte-x" "plongee/textures/960/carte-y" "plongee/textures/960/g-cle" "plongee/textures/960/d-cle" "plongee/textures/960/lumiere" "plongee/textures/960/facettes"
        "plongee/textures/480/carte-x" "plongee/textures/480/carte-y" "plongee/textures/480/g-cle" "plongee/textures/480/d-cle" "plongee/textures/480/lumiere" "plongee/textures/480/facettes"
        "plongee/images-png/sol-spectre" "plongee/images-png/sol-glacier" "stele/d-rubis-jour" "stele/d-rubis-nuit" "stele/petite-allumee-nuit" "stele/petite-allumee-jour"
    );
    LIVE.iter().find(|t| t.0 == name).map(|t| t.1).or_else(|| BRAND.iter().find(|b| Some(b.0) == name.strip_prefix("plongee/images-png/")).map(|b| b.1))
}
