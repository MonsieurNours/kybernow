//! Les images des titres. Une image trouvée sur l'ordinateur n'est jamais servie
//! telle quelle : elle est décodée dans des limites, réduite, réécrite, et
//! prend le nom de son contenu.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use image::{DynamicImage, GenericImageView, ImageFormat, ImageReader, Limits, imageops::FilterType};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::files::Go;
use super::{Found, Game, Picture, files};

/// Ce que l'on accepte de lire : le fichier, puis l'image décodée.
const MAX_FILE: u64 = 12 * 1024 * 1024;
const MAX_SIDE: u32 = 4096;
const MAX_DECODED: u64 = 80 * 1024 * 1024;
/// Ce que l'on sert.
const COVER: (u32, u32) = (400, 600);
const ICON: u32 = 256;
pub const MAX_SERVED: u64 = 400 * 1024;
/// Une icône jointe à la liste d'un prêt, et toutes celles d'une liste.
const INLINE_ICON: u32 = 128;
const MAX_INLINE: usize = 1024 * 1024;

fn decode(bytes: &[u8]) -> Option<(DynamicImage, ImageFormat)> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let format = reader.format().filter(|f| matches!(f, ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP))?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(MAX_DECODED);
    reader.limits(limits);
    let image = reader.decode().ok()?;
    (image.width() >= 8 && image.height() >= 8).then_some((image, format))
}

/// Une jaquette, son milieu gardé, en JPEG. Une image en paysage n'en fait pas une.
pub fn cover(bytes: &[u8]) -> Option<Vec<u8>> {
    let (image, _) = decode(bytes)?;
    let (w, h) = image.dimensions();
    if h * 10 < w * 11 {
        return None;
    }
    // Le plus grand 2:3 qui tient dans l'image.
    let (cw, ch) = if w * COVER.1 > h * COVER.0 { (h * COVER.0 / COVER.1, h) } else { (w, w * COVER.1 / COVER.0) };
    let image = image.crop_imm((w - cw) / 2, (h - ch) / 2, cw.max(1), ch.max(1));
    let image = if cw > COVER.0 { image.resize_exact(COVER.0, COVER.1, FilterType::CatmullRom) } else { image };
    let mut out = Vec::new();
    image.to_rgb8().write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 84)).ok()?;
    Some(out)
}

/// Une icône, transparence gardée, en PNG.
pub fn icon(bytes: &[u8]) -> Option<Vec<u8>> {
    icon_within(bytes, ICON)
}

fn icon_within(bytes: &[u8], side: u32) -> Option<Vec<u8>> {
    let (image, _) = decode(bytes)?;
    let image = if image.width().max(image.height()) > side { image.resize(side, side, FilterType::CatmullRom) } else { image };
    let mut out = Cursor::new(Vec::new());
    image.to_rgba8().write_to(&mut out, ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// Une image faite par l'agent, relue par Admin : au bon format, à la bonne
/// taille. Rend son nom, tiré de son contenu.
pub fn accept(bytes: &[u8]) -> Option<String> {
    let (image, format) = decode(bytes).filter(|_| bytes.len() as u64 <= MAX_SERVED)?;
    let (w, h) = image.dimensions();
    let extension = match format {
        ImageFormat::Jpeg if w <= COVER.0 && h <= COVER.1 => "jpg",
        ImageFormat::Png if w <= ICON && h <= ICON => "png",
        _ => return None,
    };
    Some(format!("{}.{extension}", &hex::encode(Sha256::digest(bytes))[..32]))
}

/// `<32 hex>.jpg` ou `.png`, rien d'autre : le nom vient de l'app.
pub fn is_name(name: &str) -> bool {
    name.len() == 36 && (name.ends_with(".jpg") || name.ends_with(".png")) && name[..32].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn mime(name: &str) -> &'static str {
    if name.ends_with(".png") { "image/png" } else { "image/jpeg" }
}

/// Le nom du fichier que l'agent fait d'une image : il suit le titre, sa
/// source et sa date. Une image déjà faite n'est pas refaite.
fn made_name(id: &str, source: &Path, extension: &str) -> Option<String> {
    let meta = std::fs::metadata(source).ok()?;
    let at = meta.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
    let mut h = Sha256::new();
    for part in [id, &source.display().to_string(), &at.to_string(), &meta.len().to_string()] {
        h.update(part.as_bytes());
        h.update([0]);
    }
    Some(format!("{}.{extension}", &hex::encode(h.finalize())[..32]))
}

/// Fait dans `dir` l'image de chaque jeu, la première de ses sources qui
/// convient. `program_icon` rend l'icône (PNG) d'un programme. Passé
/// `deadline`, les images qui restent attendent la prochaine lecture ; `go`
/// est regardé entre deux images. Rend les jeux, et vrai si toutes les images sont faites.
pub fn export(found: Vec<Found>, dir: &Path, deadline: Instant, program_icon: &dyn Fn(&Path) -> Option<Vec<u8>>, go: Go) -> (Vec<Game>, bool) {
    let _ = std::fs::create_dir_all(dir);
    let mut complete = true;
    let mut kept: Vec<String> = Vec::new();
    let games = found
        .into_iter()
        .map(|f| {
            let image = f.pictures.iter().find_map(|p| {
                let (source, extension) = match p {
                    Picture::Cover(p) => (p, "jpg"),
                    Picture::Icon(p) => (p, "png"),
                };
                let name = made_name(&f.id, source, extension)?;
                if !dir.join(&name).is_file() {
                    if Instant::now() >= deadline || !go() {
                        complete = false;
                        return None;
                    }
                    let bytes = match p {
                        Picture::Cover(p) => cover(&files::read(p, MAX_FILE)?)?,
                        Picture::Icon(p) => icon(&program_icon(p)?)?,
                    };
                    files::write_whole(&dir.join(&name), &bytes).ok()?;
                }
                Some(name)
            });
            kept.extend(image.clone());
            Game { id: f.id, source: f.source, name: f.name, image, played: f.played }
        })
        .collect();
    // Celles des jeux partis, ou changées depuis.
    if complete {
        clean(dir, &kept);
    }
    (games, complete)
}

/// Retire de `dir` ce qui n'est pas dans `kept`.
pub fn clean(dir: &Path, kept: &[String]) {
    for path in files::entries(dir) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if is_name(&name) && !kept.contains(&name) {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Range dans `dir` une image faite par l'agent ; rend son nom.
pub fn keep(bytes: &[u8], dir: &Path) -> Option<String> {
    let name = accept(bytes)?;
    let path = dir.join(&name);
    if !path.is_file() {
        files::write_whole(&path, bytes).ok()?;
    }
    Some(name)
}

/// Un nom de fichier donné par l'agent, dans son dossier.
pub fn made(dir: &str, name: &str) -> Option<PathBuf> {
    is_name(name).then(|| Path::new(dir).join(name))
}

/// L'image en base64, petite, pour une liste courte (les apps d'un prêt).
/// `used` : ce que la liste en contient déjà ; pleine, l'app dessine les autres.
pub fn inline(path: &Path, used: &mut usize) -> Value {
    use base64::Engine;
    let Some(bytes) = files::read(path, MAX_SERVED).filter(|_| *used < MAX_INLINE).and_then(|b| icon_within(&b, INLINE_ICON)) else { return Value::Null };
    let text = base64::engine::general_purpose::STANDARD.encode(bytes);
    *used += text.len();
    Value::from(text)
}

#[cfg(test)]
pub mod tests {
    use super::super::tests::temp;
    use super::super::{Open, Source};
    use super::*;
    use std::time::Duration;

    pub fn sample(w: u32, h: u32, format: ImageFormat) -> Vec<u8> {
        let image = image::RgbImage::from_fn(w, h, |x, y| image::Rgb([(x % 256) as u8, (y % 256) as u8, 90]));
        let mut out = Cursor::new(Vec::new());
        image.write_to(&mut out, format).unwrap();
        out.into_inner()
    }

    fn size(bytes: &[u8]) -> (u32, u32) {
        decode(bytes).unwrap().0.dimensions()
    }

    #[test]
    fn les_images_sont_reduites_et_reecrites() {
        for format in [ImageFormat::Jpeg, ImageFormat::Png, ImageFormat::WebP] {
            assert_eq!(size(&cover(&sample(600, 900, format)).unwrap()), (400, 600), "{format:?}");
        }
        // Pas un paysage ; une petite n'est pas agrandie ; un autre portrait est recadré.
        assert!(cover(&sample(1600, 900, ImageFormat::Jpeg)).is_none());
        assert_eq!(size(&cover(&sample(900, 1200, ImageFormat::Jpeg)).unwrap()), (400, 600));
        assert_eq!(size(&cover(&sample(200, 300, ImageFormat::Jpeg)).unwrap()), (200, 300));
        assert_eq!(size(&icon(&sample(512, 512, ImageFormat::Png)).unwrap()), (256, 256));
        assert_eq!(size(&icon(&sample(48, 48, ImageFormat::Png)).unwrap()), (48, 48));
        // Ce que l'agent a fait est accepté ; l'original, non.
        let made = cover(&sample(600, 900, ImageFormat::Jpeg)).unwrap();
        assert!(is_name(&accept(&made).unwrap()));
        assert_eq!(accept(&sample(600, 900, ImageFormat::Jpeg)), None);
        assert_eq!(accept(&sample(100, 100, ImageFormat::WebP)), None);
    }

    #[test]
    fn une_image_abimee_ou_demesuree_ne_donne_rien() {
        assert!(cover(b"").is_none() && cover(b"<svg/>").is_none() && cover(b"MZ\x90").is_none());
        let good = sample(600, 900, ImageFormat::Png);
        assert!(cover(&good[..good.len() / 2]).is_none());
        // Un en-tête PNG qui annonce 60 000 × 60 000.
        let mut huge = good.clone();
        huge[16..20].copy_from_slice(&60_000u32.to_be_bytes());
        huge[20..24].copy_from_slice(&60_000u32.to_be_bytes());
        assert!(cover(&huge).is_none() && accept(&huge).is_none());
        assert!(cover(&sample(4, 4, ImageFormat::Png)).is_none());
    }

    #[test]
    fn noms_d_images() {
        assert!(is_name(&format!("{}.jpg", "a1".repeat(16))) && is_name(&format!("{}.png", "0f".repeat(16))));
        for bad in ["", "../a.jpg", &format!("{}.jpg", "A1".repeat(16)), &format!("{}.gif", "a1".repeat(16)), &format!("{}/../x.jpg", "a".repeat(25))] {
            assert!(!is_name(bad), "{bad}");
        }
    }

    #[test]
    fn une_image_deja_faite_n_est_pas_refaite() {
        let dir = temp("images");
        let (source, made) = (dir.join("a.jpg"), dir.join("faites"));
        std::fs::write(&source, sample(600, 900, ImageFormat::Jpeg)).unwrap();
        let found = |pictures: Vec<Picture>| {
            let mut f = Found::new(Source::Steam, "1", "Valrouge", Open::Uri("x:".into())).unwrap();
            f.pictures = pictures;
            vec![f]
        };
        let later = Instant::now() + Duration::from_secs(60);
        let none = |_: &Path| None;
        // La première source est illisible : la suivante.
        let bad = dir.join("b.jpg");
        std::fs::write(&bad, "x").unwrap();
        let (games, complete) = export(found(vec![Picture::Cover(bad), Picture::Cover(source.clone())]), &made, later, &none, &|| true);
        let name = games[0].image.clone().unwrap();
        assert!(complete && made.join(&name).is_file());
        // Délai passé : celle qui est faite reste, une neuve attend.
        let past = Instant::now() - Duration::from_secs(1);
        assert_eq!(export(found(vec![Picture::Cover(source.clone())]), &made, past, &none, &|| true).0[0].image.as_ref(), Some(&name));
        let other = dir.join("c.jpg");
        std::fs::write(&other, sample(600, 900, ImageFormat::Jpeg)).unwrap();
        let (games, complete) = export(found(vec![Picture::Cover(other.clone())]), &made, past, &none, &|| true);
        assert!(games[0].image.is_none() && !complete && made.join(&name).is_file());
        // L'image a changé : l'ancienne part.
        let (games, _) = export(found(vec![Picture::Cover(other)]), &made, later, &none, &|| true);
        assert!(!made.join(&name).is_file());
        // L'icône d'un programme.
        let png = sample(64, 64, ImageFormat::Png);
        let (icons, _) = export(found(vec![Picture::Icon(source)]), &made, later, &|_| Some(png.clone()), &|| true);
        assert!(icons[0].image.as_ref().unwrap().ends_with(".png"));
        // Admin la range sous le nom de son contenu.
        let kept = dir.join("gardees");
        std::fs::create_dir_all(&kept).unwrap();
        assert!(keep(&std::fs::read(made.join(icons[0].image.as_ref().unwrap())).unwrap(), &kept).is_some_and(|n| kept.join(n).is_file()));
        assert_eq!(keep(b"x", &kept), None);
        let _ = (games, std::fs::remove_dir_all(dir));
    }
    #[test]
    fn les_icones_d_un_pret_tiennent_dans_une_liste() {
        let dir = temp("icones-pret");
        // Du bruit : la pire image pour PNG.
        let noise = image::RgbaImage::from_fn(256, 256, |_, _| image::Rgba(rand::random::<[u8; 4]>()));
        let mut out = Cursor::new(Vec::new());
        noise.write_to(&mut out, ImageFormat::Png).unwrap();
        let path = dir.join("a.png");
        std::fs::write(&path, out.into_inner()).unwrap();
        let mut used = 0;
        let all: Vec<Value> = (0..60).map(|_| inline(&path, &mut used)).collect();
        assert!(all[0].is_string() && all[59].is_null());
        assert!(Value::from(all).to_string().len() < 1200 * 1024);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn une_session_arrete_les_images() {
        let dir = temp("images-arret");
        let source = dir.join("a.jpg");
        std::fs::write(&source, sample(600, 900, ImageFormat::Jpeg)).unwrap();
        let found: Vec<Found> = (1..=5)
            .map(|i| {
                let mut f = Found::new(Source::Steam, &i.to_string(), &format!("Jeu {i}"), Open::Uri("x:".into())).unwrap();
                f.pictures = vec![Picture::Cover(source.clone())];
                f
            })
            .collect();
        let left = std::cell::Cell::new(2);
        let go = || left.replace(left.get() - 1) > 0;
        let (games, complete) = export(found, &dir.join("faites"), Instant::now() + Duration::from_secs(60), &|_| None, &go);
        assert_eq!((games.iter().filter(|g| g.image.is_some()).count(), complete), (2, false));
        let _ = std::fs::remove_dir_all(dir);
    }
}
