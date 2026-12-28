//! Le registre de Windows, en lecture, pour les lanceurs qui y notent leurs
//! jeux (GOG, Ubisoft Connect). Un registre simulé sert aux essais.

/// `HKEY_LOCAL_MACHINE`, vue 32 bits (celle où ces lanceurs écrivent).
pub trait Registry {
    fn text(&self, key: &str, value: &str) -> Option<String>;
    fn children(&self, key: &str) -> Vec<String>;
}

/// Sous-clés lues au plus.
#[cfg_attr(not(windows), allow(dead_code))]
const MAX_CHILDREN: u32 = 2000;

/// Hors de Windows : rien.
#[cfg(not(windows))]
pub struct Machine;

#[cfg(not(windows))]
impl Registry for Machine {
    fn text(&self, _: &str, _: &str) -> Option<String> {
        None
    }

    fn children(&self, _: &str) -> Vec<String> {
        Vec::new()
    }
}

#[cfg(windows)]
pub struct Machine;

#[cfg(windows)]
impl Registry for Machine {
    fn text(&self, key: &str, value: &str) -> Option<String> {
        use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6432KEY, RegGetValueW};
        let (key, value) = (wide(key), wide(value));
        let mut buf = vec![0u16; 4096];
        let mut len = (buf.len() * 2) as u32;
        let read = unsafe {
            RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ | RRF_SUBKEY_WOW6432KEY, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut len)
        };
        if read != 0 {
            return None;
        }
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        let text = String::from_utf16_lossy(&buf[..end]).trim().to_string();
        (!text.is_empty()).then_some(text)
    }

    fn children(&self, key: &str) -> Vec<String> {
        use windows_sys::Win32::System::Registry::{HKEY, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, RegCloseKey, RegEnumKeyExW, RegOpenKeyExW};
        let path = wide(key);
        let mut opened: HKEY = std::ptr::null_mut();
        if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, path.as_ptr(), 0, KEY_READ | KEY_WOW64_32KEY, &mut opened) } != 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        for i in 0..MAX_CHILDREN {
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            let null = std::ptr::null_mut();
            if unsafe { RegEnumKeyExW(opened, i, buf.as_mut_ptr(), &mut len, null.cast(), null.cast(), null.cast(), null.cast()) } != 0 {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        unsafe { RegCloseKey(opened) };
        out
    }
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// `(clé, valeur) → texte`.
#[cfg(test)]
#[derive(Default)]
pub struct Fake(pub std::collections::BTreeMap<(String, String), String>);

#[cfg(test)]
impl Fake {
    pub fn set(&mut self, key: &str, value: &str, text: &str) -> &mut Self {
        self.0.insert((key.into(), value.into()), text.into());
        self
    }
}

#[cfg(test)]
impl Registry for Fake {
    fn text(&self, key: &str, value: &str) -> Option<String> {
        self.0.get(&(key.to_string(), value.to_string())).cloned()
    }

    fn children(&self, key: &str) -> Vec<String> {
        let start = format!("{key}\\");
        let mut out: Vec<String> = self.0.keys().filter_map(|(k, _)| Some(k.strip_prefix(&start)?.split('\\').next()?.to_string())).collect();
        out.dedup();
        out
    }
}
