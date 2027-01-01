//! L'agrandisseur de l'image (docs/agrandissement.md) : FidelityFX Super
//! Resolution 1.0 d'AMD (licence MIT, `upscale.hlsl`), deux passes de plus dans
//! le tracé de `render.rs`, sur la carte. L'image, d'abord convertie en RVB à sa
//! propre taille (SDR en 8 bits, HDR en PQ 10 bits, comme la chaîne d'échange),
//! est agrandie à la taille affichée, puis rendue plus nette en la posant dans
//! la fenêtre. Quand agrandir, avec quelle netteté : la règle du cœur
//! (`kybernow_core::enlarge`).
//!
//! Créé au premier agrandissement : une session qui n'agrandit pas ne compile
//! rien et ne garde aucune texture.

use std::ffi::c_void;

use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

use crate::render::{blob, compile_from, viewport_at};

const SHADER: &str = include_str!("upscale.hlsl");

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Constants {
    from: [f32; 2],
    to: [f32; 2],
    origin: [f32; 2],
    sharpness: f32,
    unused: f32,
}

/// Une texture où l'on trace, puis qu'on lit.
struct Step {
    target: ID3D11RenderTargetView,
    view: ID3D11ShaderResourceView,
}

struct Steps {
    from: (u32, u32),
    to: (u32, u32),
    format: DXGI_FORMAT,
    input: Step,
    output: Step,
}

pub struct Upscaler {
    device: ID3D11Device,
    easu: ID3D11PixelShader,
    rcas: ID3D11PixelShader,
    constants: ID3D11Buffer,
    steps: Option<Steps>,
    pub timer: Timer,
}

impl Upscaler {
    pub fn new(device: &ID3D11Device) -> windows::core::Result<Self> {
        let shader = |entry| unsafe {
            let code = compile_from(SHADER, entry, s!("ps_4_0"))?;
            let mut ps = None;
            device.CreatePixelShader(blob(&code), None, Some(&mut ps))?;
            Ok::<_, windows::core::Error>(ps.unwrap())
        };
        let desc = D3D11_BUFFER_DESC {
            ByteWidth: std::mem::size_of::<Constants>() as u32,
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            ..Default::default()
        };
        let mut constants = None;
        unsafe { device.CreateBuffer(&desc, None, Some(&mut constants))? };
        Ok(Self { device: device.clone(), easu: shader(s!("ps_easu"))?, rcas: shader(s!("ps_rcas"))?, constants: constants.unwrap(), steps: None, timer: Timer::new(device)? })
    }

    /// Où tracer l'image à sa taille, avant `finish`. Les textures ne se
    /// refont que si une taille ou le format change.
    pub fn begin(&mut self, from: (u32, u32), to: (u32, u32), format: DXGI_FORMAT) -> windows::core::Result<ID3D11RenderTargetView> {
        if self.steps.as_ref().is_none_or(|s| (s.from, s.to, s.format) != (from, to, format)) {
            self.steps = None;
            self.steps = Some(Steps { from, to, format, input: self.step(from, format)?, output: self.step(to, format)? });
            log::info!("agrandissement : {}×{} → {}×{}", from.0, from.1, to.0, to.1);
        }
        Ok(self.steps.as_ref().unwrap().input.target.clone())
    }

    fn step(&self, (width, height): (u32, u32), format: DXGI_FORMAT) -> windows::core::Result<Step> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            ..Default::default()
        };
        let (mut texture, mut target, mut view) = (None, None, None);
        unsafe {
            self.device.CreateTexture2D(&desc, None, Some(&mut texture))?;
            let texture = texture.unwrap();
            self.device.CreateRenderTargetView(&texture, None, Some(&mut target))?;
            self.device.CreateShaderResourceView(&texture, None, Some(&mut view))?;
        }
        Ok(Step { target: target.unwrap(), view: view.unwrap() })
    }

    /// Agrandit l'image tracée depuis `begin`, puis la pose, plus nette, dans
    /// `screen` à `origin`. Le nuanceur de sommets et la topologie du tracé de
    /// l'image restent reliés. Sous le verrou du contexte.
    pub fn finish(&self, ctx: &ID3D11DeviceContext, screen: &ID3D11RenderTargetView, origin: (f32, f32), sharpness: f32) {
        let Some(s) = &self.steps else { return };
        let size = |(w, h): (u32, u32)| [w as f32, h as f32];
        let ([w, h], none) = (size(s.to), [None, None, None]);
        unsafe {
            ctx.OMSetBlendState(None, None, 0xFFFF_FFFF);
            ctx.PSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            for (shader, read, write, at, c) in [
                (&self.easu, &s.input.view, &s.output.target, (0.0, 0.0), Constants { from: size(s.from), to: size(s.to), ..Default::default() }),
                (&self.rcas, &s.output.view, screen, origin, Constants { from: size(s.to), to: size(s.to), origin: [origin.0, origin.1], sharpness, unused: 0.0 }),
            ] {
                // Ce qui se lit ne se trace plus, et l'inverse.
                ctx.PSSetShaderResources(0, Some(&none));
                ctx.OMSetRenderTargets(Some(&[Some(write.clone())]), None);
                ctx.UpdateSubresource(&self.constants, 0, None, &c as *const _ as *const c_void, 0, 0);
                ctx.PSSetShader(shader, None);
                ctx.PSSetShaderResources(0, Some(&[Some(read.clone())]));
                ctx.RSSetViewports(Some(&[viewport_at(at.0, at.1, w, h)]));
                ctx.Draw(3, 0);
            }
            ctx.PSSetShaderResources(0, Some(&none));
        }
    }

    /// L'image n'est plus agrandie : la mémoire de la carte est rendue.
    pub fn rest(&mut self) {
        self.steps = None;
    }
}

/// Une mesure : le tracé d'une image, entre deux heures de la carte.
struct Measure {
    clock: ID3D11Query,
    begin: ID3D11Query,
    end: ID3D11Query,
    running: bool,
}

/// Ce que l'image agrandie coûte à la carte graphique, sans jamais l'attendre :
/// la réponse d'une image se lit quelques images plus tard.
pub struct Timer {
    measures: Vec<Measure>,
    next: usize,
    open: Option<usize>,
    /// Images de suite sans aucune réponse.
    silent: u32,
}

/// Images en route au plus.
const MEASURES: usize = 6;
/// Sans une seule réponse pendant tant d'images, la carte ne sait pas dire.
const SILENT: u32 = 300;

impl Timer {
    fn new(device: &ID3D11Device) -> windows::core::Result<Self> {
        let query = |kind| {
            let mut q = None;
            unsafe { device.CreateQuery(&D3D11_QUERY_DESC { Query: kind, MiscFlags: 0 }, Some(&mut q))? };
            Ok::<_, windows::core::Error>(q.unwrap())
        };
        let measures = (0..MEASURES)
            .map(|_| Ok(Measure { clock: query(D3D11_QUERY_TIMESTAMP_DISJOINT)?, begin: query(D3D11_QUERY_TIMESTAMP)?, end: query(D3D11_QUERY_TIMESTAMP)?, running: false }))
            .collect::<windows::core::Result<_>>()?;
        Ok(Self { measures, next: 0, open: None, silent: 0 })
    }

    /// Avant le tracé. Toutes les mesures en route : cette image n'est pas comptée.
    pub fn start(&mut self, ctx: &ID3D11DeviceContext) {
        self.silent += 1;
        let m = &self.measures[self.next];
        if m.running {
            return;
        }
        unsafe {
            ctx.Begin(&m.clock);
            ctx.End(&m.begin);
        }
        self.open = Some(self.next);
    }

    /// Après le tracé de l'image, avant ce que l'app pose dessus.
    pub fn stop(&mut self, ctx: &ID3D11DeviceContext) {
        let Some(i) = self.open.take() else { return };
        let m = &mut self.measures[i];
        unsafe {
            ctx.End(&m.end);
            ctx.End(&m.clock);
        }
        m.running = true;
        self.next = (i + 1) % self.measures.len();
    }

    /// Les réponses arrivées, dans l'ordre (ms).
    pub fn answers(&mut self, ctx: &ID3D11DeviceContext) -> Vec<f64> {
        let mut all = Vec::new();
        for step in 0..self.measures.len() {
            let i = (self.next + step) % self.measures.len();
            let m = &mut self.measures[i];
            if !m.running {
                continue;
            }
            // Une réponse pas encore venue est aussi un succès : ce qui reste à zéro n'est pas arrivé.
            fn read<T: Default>(ctx: &ID3D11DeviceContext, q: &ID3D11Query) -> T {
                let mut v = T::default();
                let _ = unsafe { ctx.GetData(q, Some(&mut v as *mut T as *mut c_void), std::mem::size_of::<T>() as u32, D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32) };
                v
            }
            let clock: D3D11_QUERY_DATA_TIMESTAMP_DISJOINT = read(ctx, &m.clock);
            if clock.Frequency == 0 {
                break;
            }
            let (from, to): (u64, u64) = (read(ctx, &m.begin), read(ctx, &m.end));
            m.running = false;
            // L'horloge de la carte a changé d'allure pendant le tracé : rien à en tirer.
            if !clock.Disjoint.as_bool() && from > 0 && to > from {
                self.silent = 0;
                all.push((to - from) as f64 * 1000.0 / clock.Frequency as f64);
            }
        }
        all
    }

    /// La carte ne répond jamais : son travail ne se mesure pas.
    pub fn is_silent(&self) -> bool {
        self.silent >= SILENT
    }
}
