//! Rendu Direct3D 11 : l'image décodée (sur la carte graphique ou venue du
//! processeur) est convertie en RVB par un petit shader, à la taille de la
//! fenêtre en gardant ses proportions, puis présentée aussitôt (chaîne
//! d'échange « flip », déchirure permise sans synchro verticale). Le trait
//! du bord haut, qui signale où s'ouvre la barre de session, est tracé dans
//! la même passe, par-dessus l'image.
//!
//! HDR (docs/hdr.md, `hdr.rs`) : une image PQ / BT.2020 (P010 de la carte,
//! ou 10 bits du processeur) part telle quelle dans une chaîne d'échange
//! 10 bits (`R10G10B10A2`, espace `RGB_FULL_G2084_NONE_P2020`, métadonnées
//! HDR10 par `SetHDRMetaData`) quand l'écran de la fenêtre est en HDR, avec
//! la courbe BT.2390 si le flux dépasse sa crête ; sur un écran SDR, le
//! shader la ramène au SDR. La chaîne change de format à la volée.
//!
//! Un `Renderer` par écran (fenêtre), tous sur l'appareil de la session
//! (`gpu.rs`) : le tracé d'une image est une suite d'appels sur le contexte
//! partagé, tenue sous son verrou ; la présentation se fait dehors, et
//! n'attend jamais la synchro verticale à l'intérieur de Direct3D (la chaîne
//! d'échange a son objet d'attente, attendu avant le tracé) : un écran à 60 Hz
//! ne retient pas celui à 160 Hz.

use std::ffi::c_void;
use std::sync::Arc;

use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_10_0,
    D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST,
    D3D_SRV_DIMENSION_TEXTURE2D, ID3DBlob,
};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::Threading::WaitForSingleObjectEx;
use windows::core::{BOOL, Interface, PCSTR, s};

use crate::decoder::ff::*;
use crate::decoder::{frame_hdr, is_hw_frame};
use crate::gpu::{ContextLock, Gpu};
use crate::hdr::{self, FrameHdr, Output, ScreenHdr};
use kybernow_core::enlarge::Enlarge;
use crate::overlay::{Glass, Layer, Slot};
use crate::upscaler::Upscaler;
use crate::video::Link;
use kybernow_core::upscale::Draw;

const SHADER: &str = include_str!("render.hlsl");

/// Trait du bord haut, en points : 220 × 3, cerné d'un filet sombre d'un point (dans le shader).
const HINT_WIDTH: f32 = 222.0;
const HINT_HEIGHT: f32 = 4.0;
/// Le verre floute une image réduite : à cette finesse, son écart type (26 points) y fait 6,5.
const GLASS_STEP: f32 = 6.5;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Params {
    m: [[f32; 4]; 3],
    mode: u32,
    /// Taille du trait du bord haut en pixels (lue par `ps_hint` seulement).
    hint_px: [f32; 2],
    pad: f32,
    /// Sortie et courbes (`hdr::Tone`).
    out_mode: u32,
    tone: u32,
    src_pq: f32,
    dst_pq: f32,
    sdr_white: f32,
    hint_level: f32,
    dst_lo_pq: f32,
    pad2: f32,
    /// Verre : sa place et la taille de la fenêtre, puis ses rayons (`ps_glass`).
    area: [f32; 4],
    corners: [f32; 4],
}

impl Params {
    fn set_tone(&mut self, t: &hdr::Tone) {
        self.out_mode = t.rules.out_mode;
        self.tone = t.rules.tone as u32;
        self.src_pq = t.rules.src_pq as f32;
        self.dst_pq = t.rules.dst_pq as f32;
        self.dst_lo_pq = t.rules.dst_lo_pq as f32;
        self.sdr_white = t.rules.sdr_white as f32;
        self.hint_level = t.hint_level;
    }
}

/// Disposition des plans de l'image dans nos textures.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Layout {
    /// NV12 : luminance, puis chrominance entrelacée à demi-résolution.
    Nv12,
    /// P010 (carte graphique, 10 bits) : comme le NV12, sur 16 bits, le code
    /// dans les 10 bits du haut.
    P010,
    /// Trois plans (Y, U, V), en 4:2:0 ou 4:4:4 ; `wide` : 16 bits par
    /// échantillon (10 bits par le processeur, code dans les bits du bas).
    Planar { chroma_shift: u32, wide: bool },
    /// AYUV 4:4:4 (carte graphique) : V, U, Y, A.
    Ayuv,
}

struct Planes {
    layout: Layout,
    width: u32,
    height: u32,
    textures: Vec<ID3D11Texture2D>,
    views: Vec<ID3D11ShaderResourceView>,
}

/// Un rendu par le processeur (WARP, « Microsoft Basic Render Driver ») : bien
/// trop lent pour agrandir une image.
pub fn is_software(device: &ID3D11Device) -> bool {
    unsafe {
        let Ok(adapter) = device.cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()).and_then(|a| a.cast::<IDXGIAdapter1>()) else { return false };
        adapter.GetDesc1().is_ok_and(|d| d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || (d.VendorId, d.DeviceId) == (0x1414, 0x8c))
    }
}

/// Nom de la carte graphique de l'appareil Direct3D.
pub fn adapter_name(device: &ID3D11Device) -> String {
    unsafe {
        let Ok(dxgi) = device.cast::<IDXGIDevice>() else { return String::new() };
        let Ok(adapter) = dxgi.GetAdapter() else { return String::new() };
        let Ok(desc) = adapter.GetDesc() else { return String::new() };
        let n = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
        String::from_utf16_lossy(&desc.Description[..n])
    }
}

pub fn create_device() -> windows::core::Result<(ID3D11Device, ID3D11DeviceContext)> {
    let levels = [
        D3D_FEATURE_LEVEL_11_1,
        D3D_FEATURE_LEVEL_11_0,
        D3D_FEATURE_LEVEL_10_1,
        D3D_FEATURE_LEVEL_10_0,
    ];
    let attempts = [
        (D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT),
        (D3D_DRIVER_TYPE_HARDWARE, D3D11_CREATE_DEVICE_BGRA_SUPPORT),
        (D3D_DRIVER_TYPE_WARP, D3D11_CREATE_DEVICE_BGRA_SUPPORT),
    ];
    let mut last = None;
    for (driver, flags) in attempts {
        let mut device = None;
        let mut context = None;
        let mut level = D3D_FEATURE_LEVEL::default();
        let r = unsafe {
            D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                flags,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                Some(&mut level),
                Some(&mut context),
            )
        };
        match r {
            Ok(()) => {
                let device: ID3D11Device = device.unwrap();
                // FFmpeg décode sur le même appareil depuis ses fils.
                if let Ok(mt) = device.cast::<ID3D11Multithread>() {
                    unsafe { let _ = mt.SetMultithreadProtected(true); }
                }
                log::info!("Direct3D 11 : niveau {:#x}, {:?}", level.0, driver);
                return Ok((device, context.unwrap()));
            }
            Err(e) => last = Some(e),
        }
    }
    Err(last.unwrap())
}

pub(crate) fn compile(entry: PCSTR, target: PCSTR) -> windows::core::Result<ID3DBlob> {
    compile_from(SHADER, entry, target)
}

pub(crate) fn compile_from(source: &str, entry: PCSTR, target: PCSTR) -> windows::core::Result<ID3DBlob> {
    let mut code = None;
    let mut errors = None;
    let r = unsafe {
        D3DCompile(
            source.as_ptr() as *const c_void,
            source.len(),
            s!("kybernow"),
            None,
            None,
            entry,
            target,
            0,
            0,
            &mut code,
            Some(&mut errors),
        )
    };
    if let Err(e) = r {
        if let Some(b) = errors {
            let text = unsafe {
                std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize())
            };
            log::error!("shader : {}", String::from_utf8_lossy(text));
        }
        return Err(e);
    }
    Ok(code.unwrap())
}

/// Ce qui trace les surfaces de l'app dans l'image (`overlay.rs`) : témoins, chiffres épinglés, verre.
struct OverlayGpu {
    layer: ID3D11PixelShader,
    blur: ID3D11PixelShader,
    glass: ID3D11PixelShader,
    blend: ID3D11BlendState,
}

impl OverlayGpu {
    fn new(device: &ID3D11Device) -> windows::core::Result<Self> {
        let shader = |entry| unsafe {
            let code = compile(entry, s!("ps_4_0"))?;
            let mut ps = None;
            device.CreatePixelShader(blob(&code), None, Some(&mut ps))?;
            Ok::<_, windows::core::Error>(ps.unwrap())
        };
        let mut desc = D3D11_BLEND_DESC::default();
        desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
            BlendEnable: BOOL(1),
            SrcBlend: D3D11_BLEND_ONE,
            DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D11_BLEND_OP_ADD,
            SrcBlendAlpha: D3D11_BLEND_ONE,
            DestBlendAlpha: D3D11_BLEND_ZERO,
            BlendOpAlpha: D3D11_BLEND_OP_ADD,
            RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
        };
        let mut blend = None;
        unsafe { device.CreateBlendState(&desc, Some(&mut blend))? };
        Ok(Self { layer: shader(s!("ps_layer"))?, blur: shader(s!("ps_blur"))?, glass: shader(s!("ps_glass"))?, blend: blend.unwrap() })
    }
}

/// Une image de l'app, gardée sur la carte tant qu'elle ne change pas.
struct LayerGpu {
    layer: Arc<Layer>,
    view: ID3D11ShaderResourceView,
}

/// Les deux images réduites du flou : chacune se trace et se lit.
struct Blurred {
    size: (u32, u32),
    hdr: bool,
    targets: [(ID3D11RenderTargetView, ID3D11ShaderResourceView); 2],
}

/// Shader et mélange du trait du bord haut (couleur au prorata de son
/// opacité, image dessous pour le reste).
fn hint_pipeline(device: &ID3D11Device) -> windows::core::Result<(ID3D11PixelShader, ID3D11BlendState)> {
    unsafe {
        let code = compile(s!("ps_hint"), s!("ps_4_0"))?;
        let mut ps = None;
        device.CreatePixelShader(blob(&code), None, Some(&mut ps))?;
        let mut desc = D3D11_BLEND_DESC::default();
        desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
            BlendEnable: BOOL(1),
            SrcBlend: D3D11_BLEND_SRC_ALPHA,
            DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D11_BLEND_OP_ADD,
            SrcBlendAlpha: D3D11_BLEND_ONE,
            DestBlendAlpha: D3D11_BLEND_ZERO,
            BlendOpAlpha: D3D11_BLEND_OP_ADD,
            RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
        };
        let mut blend = None;
        device.CreateBlendState(&desc, Some(&mut blend))?;
        Ok((ps.unwrap(), blend.unwrap()))
    }
}

pub(crate) fn blob(b: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()) }
}

/// L'objet d'attente d'une chaîne d'échange (un handle de Windows, valable
/// de tout fil tant que la chaîne vit), fermé avec le rendu : sans quoi
/// chaque fenêtre de chaque session en laissait un ouvert.
struct WaitHandle(HANDLE);

unsafe impl Send for WaitHandle {}

impl Drop for WaitHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub struct Renderer {
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    /// Verrou du contexte partagé (`gpu.rs`) : tenu pendant une suite d'appels.
    lock: Arc<ContextLock>,
    swapchain: IDXGISwapChain1,
    /// Drapeaux de la chaîne d'échange, repris à chaque `ResizeBuffers`.
    swap_flags: DXGI_SWAP_CHAIN_FLAG,
    /// Objet d'attente de la chaîne : signalé quand une image de plus peut
    /// partir sans attendre (`None` : la chaîne n'en a pas).
    latency_wait: Option<WaitHandle>,
    rtv: Option<ID3D11RenderTargetView>,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    /// Trait du bord haut : son shader, et le mélange qui le pose sur l'image
    /// (rien si l'un des deux n'a pas pu être créé : l'image se montre sans le trait).
    hint_gpu: Option<(ID3D11PixelShader, ID3D11BlendState)>,
    /// Échelle (en centièmes) du trait en place sur le dernier tracé ; 0 : aucun.
    hint: u32,
    /// Ce que l'app trace dans l'image (`overlay.rs`), l'état du dernier tracé, et de quoi le tracer : créé
    /// à la première surface, jamais pour une session qui n'en montre pas.
    overlay: Arc<Slot>,
    overlay_turn: u64,
    overlay_gpu: Option<OverlayGpu>,
    overlay_failed: bool,
    layers: Vec<LayerGpu>,
    blurred: Option<Blurred>,
    /// Agrandissement (docs/agrandissement.md) : la règle de la session, cet
    /// écran pour elle, et l'état du dernier tracé. L'agrandisseur se crée à la
    /// première image agrandie.
    link: Option<Arc<Link>>,
    screen_id: u32,
    enlarge_turn: u64,
    upscaler: Option<Upscaler>,
    /// La taille vient de changer : l'image étirée est à redessiner alors.
    settles: Option<std::time::Instant>,
    sampler: ID3D11SamplerState,
    cbuf: ID3D11Buffer,
    planes: Option<Planes>,
    params: Params,
    size: (u32, u32),
    tearing: bool,
    pub vsync: bool,
    present_failed: bool,
    /// La carte graphique est perdue (pilote mis à jour, TDR, eGPU débranché,
    /// certaines sorties de veille) : la raison. Le fil de l'image recrée
    /// alors la carte de la session et ce rendu (`video.rs`).
    lost: Option<String>,
    /// La vignette de l'accueil n'est faite que pour l'écran principal.
    snapshots: bool,
    /// Copie réduite de l'image (accueil : dernière image de la session).
    snap: Option<(ID3D11Texture2D, ID3D11RenderTargetView, u32, u32)>,
    last_snap: Option<std::time::Instant>,
    /// HDR : la chaîne d'échange en espace PQ (10 bits, `swapchain3` pour
    /// l'espace, `swapchain4` pour les métadonnées).
    swapchain3: Option<IDXGISwapChain3>,
    swapchain4: Option<IDXGISwapChain4>,
    hdr_chain: bool,
    /// L'écran de la fenêtre (posé par le fil de l'image d'après `Shared`).
    screen: ScreenHdr,
    /// La chaîne a refusé l'espace PQ sur cet écran : image ramenée au SDR
    /// jusqu'au prochain changement de l'écran.
    pq_refused: bool,
    /// Ce que montre la dernière image (le journal note chaque changement).
    output: Output,
    /// Métadonnées HDR10 du flux, la dernière vue (gardée d'une image à l'autre).
    stream_hdr: FrameHdr,
    /// Métadonnées données à la chaîne d'échange.
    meta_sent: Option<hdr::Hdr10>,
}

/// Largeur de la dernière image gardée pour l'accueil.
const SNAP_WIDTH: u32 = 1280;

/// Pourquoi une image n'a pas pu être montrée.
#[derive(Debug)]
pub enum DrawError {
    /// L'image ne peut pas être montrée telle quelle (format de la carte non
    /// pris en charge) : il faut décoder par le processeur.
    Unsupported(String),
    /// La carte graphique est perdue : rien ne se montrera plus sur cet
    /// appareil, il faut le recréer (pas un repli sur le processeur).
    Lost(String),
}

impl std::fmt::Display for DrawError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DrawError::Unsupported(e) => f.write_str(e),
            DrawError::Lost(e) => write!(f, "carte graphique perdue ({e})"),
        }
    }
}

/// `Present` ou un appel de l'appareil a échoué parce que la carte est
/// perdue (`DXGI_ERROR_DEVICE_REMOVED`, `DXGI_ERROR_DEVICE_RESET`), ou
/// l'appareil le dit (`GetDeviceRemovedReason`).
fn device_lost(device: &ID3D11Device, hr: windows::core::HRESULT) -> Option<String> {
    if hr == DXGI_ERROR_DEVICE_REMOVED || hr == DXGI_ERROR_DEVICE_RESET {
        let reason = unsafe { device.GetDeviceRemovedReason() };
        return Some(format!("{hr:?}, raison {reason:?}"));
    }
    unsafe { device.GetDeviceRemovedReason() }.err().map(|e| format!("{hr:?}, raison {:?}", e.code()))
}

impl Drop for Renderer {
    fn drop(&mut self) {
        if let Some(l) = &self.link {
            l.enlarge.forget(self.screen_id);
        }
    }
}

impl Renderer {
    pub fn new(gpu: &Gpu, hwnd: HWND, size: (u32, u32), vsync: bool) -> windows::core::Result<Self> {
        let (device, ctx) = (gpu.device.clone(), gpu.ctx.clone());
        unsafe {
            let dxgi_device: IDXGIDevice1 = device.cast()?;
            let _ = dxgi_device.SetMaximumFrameLatency(1);
            let adapter = dxgi_device.GetAdapter()?;
            let factory: IDXGIFactory2 = adapter.GetParent()?;
            let mut tearing = BOOL(0);
            if let Ok(f5) = factory.cast::<IDXGIFactory5>() {
                let _ = f5.CheckFeatureSupport(
                    DXGI_FEATURE_PRESENT_ALLOW_TEARING,
                    &mut tearing as *mut _ as *mut c_void,
                    std::mem::size_of::<BOOL>() as u32,
                );
            }
            let tearing = tearing.as_bool();
            let base_flags = if tearing { DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING.0 } else { 0 };
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: size.0.max(1),
                Height: size.1.max(1),
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_NONE,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                Flags: base_flags as u32,
                ..Default::default()
            };
            // Avec son objet d'attente d'abord ; sans lui si la carte le refuse.
            let waitable = base_flags | DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0;
            let (swapchain, swap_flags, latency_wait) =
                match factory.CreateSwapChainForHwnd(&device, hwnd, &DXGI_SWAP_CHAIN_DESC1 { Flags: waitable as u32, ..desc }, None, None) {
                    Ok(sc) => {
                        let wait = sc.cast::<IDXGISwapChain2>().ok().and_then(|sc2| {
                            sc2.SetMaximumFrameLatency(1).ok()?;
                            let h = sc2.GetFrameLatencyWaitableObject();
                            (!h.is_invalid()).then_some(WaitHandle(h))
                        });
                        (sc, waitable, wait)
                    }
                    Err(e) => {
                        log::warn!("chaîne d'échange sans objet d'attente : {e}");
                        (factory.CreateSwapChainForHwnd(&device, hwnd, &desc, None, None)?, base_flags, None)
                    }
                };
            let _ = factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER);

            let vsb = compile(s!("vs"), s!("vs_4_0"))?;
            let psb = compile(s!("ps"), s!("ps_4_0"))?;
            let mut vs = None;
            device.CreateVertexShader(blob(&vsb), None, Some(&mut vs))?;
            let mut ps = None;
            device.CreatePixelShader(blob(&psb), None, Some(&mut ps))?;
            let hint_gpu = hint_pipeline(&device)
                .inspect_err(|e| log::warn!("trait du bord haut : {e}"))
                .ok();
            let sdesc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                MaxLOD: f32::MAX,
                ..Default::default()
            };
            let mut sampler = None;
            device.CreateSamplerState(&sdesc, Some(&mut sampler))?;
            let bdesc = D3D11_BUFFER_DESC {
                ByteWidth: std::mem::size_of::<Params>() as u32,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                ..Default::default()
            };
            let mut cbuf = None;
            device.CreateBuffer(&bdesc, None, Some(&mut cbuf))?;
            log::info!(
                "chaîne d'échange : déchirure {}, objet d'attente {}",
                if tearing { "permise" } else { "non prise en charge" },
                if latency_wait.is_some() { "oui" } else { "non" }
            );
            let mut r = Self {
                device,
                ctx,
                lock: gpu.lock.clone(),
                swapchain,
                swap_flags: DXGI_SWAP_CHAIN_FLAG(swap_flags),
                latency_wait,
                rtv: None,
                vs: vs.unwrap(),
                ps: ps.unwrap(),
                hint_gpu,
                hint: 0,
                overlay: Arc::default(),
                overlay_turn: 0,
                overlay_gpu: None,
                overlay_failed: false,
                layers: Vec::new(),
                blurred: None,
                link: None,
                screen_id: kybernow_core::enlarge::new_screen(),
                enlarge_turn: 0,
                upscaler: None,
                settles: None,
                sampler: sampler.unwrap(),
                cbuf: cbuf.unwrap(),
                planes: None,
                params: Params::default(),
                size,
                tearing,
                vsync,
                present_failed: false,
                lost: None,
                snapshots: true,
                snap: None,
                last_snap: None,
                swapchain3: None,
                swapchain4: None,
                hdr_chain: false,
                screen: ScreenHdr::default(),
                pq_refused: false,
                output: Output::Sdr,
                stream_hdr: FrameHdr::default(),
                meta_sent: None,
            };
            r.swapchain3 = r.swapchain.cast::<IDXGISwapChain3>().ok();
            r.swapchain4 = r.swapchain.cast::<IDXGISwapChain4>().ok();
            r.create_rtv()?;
            Ok(r)
        }
    }

    fn create_rtv(&mut self) -> windows::core::Result<()> {
        unsafe {
            let back: ID3D11Texture2D = self.swapchain.GetBuffer(0)?;
            let mut rtv = None;
            self.device.CreateRenderTargetView(&back, None, Some(&mut rtv))?;
            self.rtv = rtv;
        }
        Ok(())
    }

    /// Nouvelle taille de la fenêtre (pixels). Vrai quand la chaîne
    /// d'échange a changé de taille : l'image en place est alors à redessiner
    /// (`redraw`), sinon Windows la montre à l'ancienne taille, collée en
    /// haut à gauche, jusqu'à l'image suivante (bureau immobile).
    pub fn resize(&mut self, size: (u32, u32)) -> bool {
        if size == self.size || size.0 == 0 || size.1 == 0 {
            return false;
        }
        // Toutes les vues de la chaîne d'échange relâchées avant
        // ResizeBuffers ; la taille n'est retenue qu'en cas de réussite (sinon
        // on réessaie au prochain tour du fil de l'image).
        self.rtv = None;
        let lock = self.lock.clone();
        let _held = lock.lock();
        let resized = unsafe {
            self.ctx.ClearState();
            self.ctx.Flush();
            match self.swapchain.ResizeBuffers(0, size.0, size.1, DXGI_FORMAT_UNKNOWN, self.swap_flags) {
                Ok(()) => {
                    self.size = size;
                    true
                }
                Err(e) => {
                    log::warn!("ResizeBuffers : {e}");
                    false
                }
            }
        };
        if let Err(e) = self.create_rtv() {
            log::warn!("vue de la chaîne d'échange : {e}");
            return false;
        }
        resized
    }

    fn texture(&self, w: u32, h: u32, format: DXGI_FORMAT) -> windows::core::Result<ID3D11Texture2D> {
        self.texture_with(w, h, format, D3D11_BIND_SHADER_RESOURCE.0 as u32)
    }

    fn texture_with(&self, w: u32, h: u32, format: DXGI_FORMAT, bind: u32) -> windows::core::Result<ID3D11Texture2D> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: bind,
            ..Default::default()
        };
        let mut t = None;
        unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut t))? };
        Ok(t.unwrap())
    }

    fn view(&self, t: &ID3D11Texture2D, format: DXGI_FORMAT) -> windows::core::Result<ID3D11ShaderResourceView> {
        let desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
            Format: format,
            ViewDimension: D3D_SRV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: 0, MipLevels: 1 },
            },
        };
        let mut v = None;
        unsafe { self.device.CreateShaderResourceView(t, Some(&desc), Some(&mut v))? };
        Ok(v.unwrap())
    }

    fn ensure_planes(&mut self, layout: Layout, w: u32, h: u32) -> windows::core::Result<()> {
        if let Some(p) = &self.planes {
            if p.layout == layout && p.width == w && p.height == h {
                return Ok(());
            }
        }
        let (textures, views) = match layout {
            Layout::Nv12 => {
                let t = self.texture(w, h, DXGI_FORMAT_NV12)?;
                let y = self.view(&t, DXGI_FORMAT_R8_UNORM)?;
                let uv = self.view(&t, DXGI_FORMAT_R8G8_UNORM)?;
                (vec![t], vec![y, uv])
            }
            Layout::P010 => {
                let t = self.texture(w, h, DXGI_FORMAT_P010)?;
                let y = self.view(&t, DXGI_FORMAT_R16_UNORM)?;
                let uv = self.view(&t, DXGI_FORMAT_R16G16_UNORM)?;
                (vec![t], vec![y, uv])
            }
            Layout::Ayuv => {
                let t = self.texture(w, h, DXGI_FORMAT_AYUV)?;
                let v = self.view(&t, DXGI_FORMAT_R8G8B8A8_UNORM)?;
                (vec![t], vec![v])
            }
            Layout::Planar { chroma_shift, wide } => {
                let (cw, ch) = ((w + chroma_shift) >> chroma_shift, (h + chroma_shift) >> chroma_shift);
                let format = if wide { DXGI_FORMAT_R16_UNORM } else { DXGI_FORMAT_R8_UNORM };
                let mut ts = Vec::new();
                let mut vs = Vec::new();
                for (pw, ph) in [(w, h), (cw, ch), (cw, ch)] {
                    let t = self.texture(pw, ph, format)?;
                    vs.push(self.view(&t, format)?);
                    ts.push(t);
                }
                (ts, vs)
            }
        };
        log::info!("textures de l'image : {layout:?} {w}×{h}");
        self.planes = Some(Planes { layout, width: w, height: h, textures, views });
        Ok(())
    }

    /// La carte est perdue : la raison (vu par `present` ou par un appel de
    /// l'appareil en échec).
    pub fn lost(&self) -> Option<&str> {
        self.lost.as_deref()
    }

    /// Faite pour l'écran principal seulement : la vignette de l'accueil.
    pub fn set_snapshots(&mut self, on: bool) {
        self.snapshots = on;
    }

    /// Une erreur de l'appareil : perte de la carte (notée, `Lost`) ou format
    /// que la carte refuse (`Unsupported`).
    fn failed(&mut self, e: windows::core::Error) -> DrawError {
        match device_lost(&self.device, e.code()) {
            Some(why) => {
                self.lost.get_or_insert(why.clone());
                DrawError::Lost(why)
            }
            None => DrawError::Unsupported(e.to_string()),
        }
    }

    /// Copie l'image décodée dans nos textures.
    fn upload(&mut self, f: &AVFrame) -> Result<(), DrawError> {
        let (w, h) = (f.width as u32, f.height as u32);
        if is_hw_frame(f) {
            let src = f.data[0] as *mut c_void;
            let index = f.data[1] as usize as u32;
            let src = unsafe { ID3D11Texture2D::from_raw_borrowed(&src) }
                .ok_or_else(|| DrawError::Unsupported("texture absente".into()))?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            unsafe { src.GetDesc(&mut desc) };
            let layout = match desc.Format {
                DXGI_FORMAT_NV12 => Layout::Nv12,
                DXGI_FORMAT_P010 => Layout::P010,
                DXGI_FORMAT_AYUV => Layout::Ayuv,
                other => return Err(DrawError::Unsupported(format!("format de la carte {other:?}"))),
            };
            // Largeur et hauteur paires pour le NV12 et le P010.
            let (w, h) = if matches!(layout, Layout::Nv12 | Layout::P010) { (w & !1, h & !1) } else { (w, h) };
            if let Err(e) = self.ensure_planes(layout, w, h) {
                return Err(self.failed(e));
            }
            let dst = &self.planes.as_ref().unwrap().textures[0];
            let bx = D3D11_BOX { left: 0, top: 0, front: 0, right: w, bottom: h, back: 1 };
            unsafe { self.ctx.CopySubresourceRegion(dst, 0, 0, 0, 0, src, index, Some(&bx)) };
            return Ok(());
        }
        // Décodage par le processeur : trois plans.
        let layout = match f.format {
            AV_PIX_FMT_YUV420P | AV_PIX_FMT_YUVJ420P => Layout::Planar { chroma_shift: 1, wide: false },
            AV_PIX_FMT_YUV444P | AV_PIX_FMT_YUVJ444P => Layout::Planar { chroma_shift: 0, wide: false },
            AV_PIX_FMT_YUV420P10LE => Layout::Planar { chroma_shift: 1, wide: true },
            other => return Err(DrawError::Unsupported(format!("format d'image {other}"))),
        };
        if let Err(e) = self.ensure_planes(layout, w, h) {
                return Err(self.failed(e));
            }
        let planes = self.planes.as_ref().unwrap();
        for i in 0..3 {
            unsafe {
                self.ctx.UpdateSubresource(&planes.textures[i], 0, None, f.data[i] as *const c_void, f.linesize[i] as u32, 0);
            }
        }
        Ok(())
    }

    /// Montre une image décodée et la présente aussitôt. `hint` : échelle (en
    /// centièmes) du trait du bord haut posé par-dessus ; 0 : aucun.
    pub fn draw(&mut self, f: &AVFrame, hint: u32, stream_hdr: bool) -> Result<(), DrawError> {
        if let Some(why) = &self.lost {
            return Err(DrawError::Lost(why.clone()));
        }
        // L'attente de la chaîne avant de prendre le verrou : un autre écran
        // continue de tracer pendant qu'on attend la synchro de celui-ci.
        self.wait_ready();
        let lock = self.lock.clone();
        let (fw, fh, painted) = {
            let _held = lock.lock();
            self.upload(f)?;
            let planes = self.planes.as_ref().unwrap();
            let layout = planes.layout;
            self.params.mode = match layout {
                Layout::Nv12 | Layout::P010 => 0,
                Layout::Planar { .. } => 1,
                Layout::Ayuv => 2,
            };
            let (bits, unit) = match layout {
                Layout::P010 => (10, 64.0 / 65535.0),
                Layout::Planar { wide: true, .. } => (10, 1.0 / 65535.0),
                _ => (8, 1.0 / 255.0),
            };
            self.params.m = hdr::yuv_matrix(f.colorspace as i32, f.color_range as i32 == 2, bits, unit);
            let (fw, fh) = (planes.width, planes.height);
            let pq = hdr::frame_is_pq(f.color_trc as i32, bits == 10, stream_hdr);
            self.choose_output(pq, if pq { frame_hdr(f) } else { FrameHdr::default() });
            (fw, fh, self.encode(hint))
        };
        if painted {
            self.present();
            // Après la présentation : rien ne retarde l'image à l'écran.
            let _held = lock.lock();
            self.snapshot(fw, fh);
        }
        match &self.lost {
            Some(why) => Err(DrawError::Lost(why.clone())),
            None => Ok(()),
        }
    }

    /// Montre une image PyroWave (`pyrowave.rs`) : ses trois plans (Y, Cb,
    /// Cr ; R8 en SDR, R16 en HDR10) copiés des textures partagées du
    /// décodeur dans les nôtres, puis le même tracé que pour FFmpeg (mode
    /// « trois plans »). Valeurs : PyroWave écrit la valeur normalisée v, soit
    /// le code v · 255 en 8 bits, et en 16 bits la convention P010 de la
    /// Station (10 bits en haut de 16). Métadonnées HDR10 : celles du paquet
    /// de configuration version 2 (`meta`, `hdr::pyrowave_meta`, KYB-29) ;
    /// sans elles (version 1, Station d'avant), crête par défaut (1 000 nits).
    pub fn draw_pyrowave(&mut self, dec: &mut crate::pyrowave::Decoder, c: crate::pyrowave::Config, meta: FrameHdr, hint: u32) -> Result<(), DrawError> {
        if let Some(why) = &self.lost {
            return Err(DrawError::Lost(why.clone()));
        }
        self.wait_ready();
        let lock = self.lock.clone();
        let (fw, fh, painted) = {
            let _held = lock.lock();
            let layout = Layout::Planar { chroma_shift: if c.chroma444 { 0 } else { 1 }, wide: c.hdr };
            if let Err(e) = self.ensure_planes(layout, c.width, c.height) {
                return Err(self.failed(e));
            }
            let planes = self.planes.as_ref().unwrap();
            dec.copy_into(&self.ctx, &planes.textures).map_err(DrawError::Unsupported)?;
            self.params.mode = 1;
            // AVCOL_SPC_BT709 (1) en SDR, BT2020_NCL (9) en HDR10.
            let (space, bits, unit) = if c.hdr { (9, 10, 64.0 / 65535.0) } else { (1, 8, 1.0 / 255.0) };
            self.params.m = hdr::yuv_matrix(space, c.full_range, bits, unit);
            self.choose_output(c.hdr, meta);
            (c.width, c.height, self.encode(hint))
        };
        if painted {
            self.present();
            let _held = lock.lock();
            self.snapshot(fw, fh);
        }
        match &self.lost {
            Some(why) => Err(DrawError::Lost(why.clone())),
            None => Ok(()),
        }
    }

    /// L'écran de la fenêtre a changé (HDR allumé ou coupé, fenêtre glissée
    /// sur un autre écran, luminosités) : pris à l'image suivante.
    pub fn set_screen(&mut self, screen: ScreenHdr) {
        if screen != self.screen {
            self.screen = screen;
            self.pq_refused = false;
        }
    }

    /// La sortie de cette image (`hdr::Output`), la chaîne d'échange au bon
    /// format, les constantes du shader et les métadonnées HDR10. Sous le
    /// verrou du contexte.
    fn choose_output(&mut self, pq: bool, seen: FrameHdr) {
        if pq {
            if !seen.is_empty() {
                self.stream_hdr = seen;
            }
        }
        let mut output = Output::of(pq, self.screen.hdr && !self.pq_refused);
        let hdr_chain = output == Output::Pq;
        if hdr_chain != self.hdr_chain && !self.set_chain(hdr_chain) && output == Output::Pq {
            self.pq_refused = true;
            output = Output::PqToSdr;
        }
        let peak = hdr::content_peak(self.stream_hdr.max_cll, self.stream_hdr.mastering_max);
        let luminance = self.screen.luminance;
        let t = hdr::tone(output, peak, luminance);
        self.params.set_tone(&t);
        if output != self.output {
            log::info!(
                "image : {} (crête du flux {peak:.0} nits, écran {}{})",
                match output {
                    Output::Sdr => "SDR",
                    Output::Pq => "HDR, chaîne d'échange PQ 10 bits",
                    Output::PqToSdr => "HDR ramené au SDR",
                },
                if self.screen.hdr { "HDR" } else { "SDR" },
                if t.rules.tone { ", courbe BT.2390 vers l'écran" } else { "" }
            );
            self.output = output;
        }
        if output == Output::Pq {
            let meta = hdr::hdr10_for(peak, self.stream_hdr.mastering_min.unwrap_or(0.0), self.stream_hdr.max_fall, &t, luminance);
            if self.meta_sent != Some(meta) {
                self.meta_sent = Some(meta);
                self.send_metadata(&meta);
            }
        }
    }

    /// La chaîne d'échange en 10 bits espace PQ BT.2020 (`hdr`), ou en 8 bits
    /// sRGB. Faux si la carte ou l'écran refusent (elle reste alors en 8 bits).
    fn set_chain(&mut self, hdr: bool) -> bool {
        let Some(sc3) = self.swapchain3.clone() else { return !hdr };
        let (format, space) = if hdr {
            (DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020)
        } else {
            (DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709)
        };
        self.rtv = None;
        let done = unsafe {
            self.ctx.ClearState();
            self.ctx.Flush();
            (|| -> windows::core::Result<()> {
                self.swapchain.ResizeBuffers(0, self.size.0.max(1), self.size.1.max(1), format, self.swap_flags)?;
                if hdr {
                    let support = sc3.CheckColorSpaceSupport(space)?;
                    if support & DXGI_SWAP_CHAIN_COLOR_SPACE_SUPPORT_FLAG_PRESENT.0 as u32 == 0 {
                        return Err(windows::core::Error::new(windows::Win32::Foundation::E_FAIL, "espace PQ refusé pour cet écran"));
                    }
                }
                sc3.SetColorSpace1(space)
            })()
        };
        let ok = done.is_ok();
        match done {
            Ok(()) => {
                self.hdr_chain = hdr;
                self.meta_sent = None;
                log::info!("chaîne d'échange : {}", if hdr { "10 bits, PQ BT.2020" } else { "8 bits, sRGB" });
            }
            Err(e) => {
                log::warn!("chaîne d'échange {} : {e}", if hdr { "HDR" } else { "SDR" });
                if hdr {
                    // De retour en 8 bits.
                    unsafe {
                        let _ = self.swapchain.ResizeBuffers(0, self.size.0.max(1), self.size.1.max(1), DXGI_FORMAT_B8G8R8A8_UNORM, self.swap_flags);
                        let _ = sc3.SetColorSpace1(DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
                    }
                    self.hdr_chain = false;
                }
            }
        }
        if let Err(e) = self.create_rtv() {
            log::warn!("vue de la chaîne d'échange : {e}");
        }
        ok && self.rtv.is_some()
    }

    /// Les métadonnées HDR10 de l'image pour l'écran (primaires BT.2020, blanc D65).
    fn send_metadata(&self, m: &hdr::Hdr10) {
        let Some(sc4) = &self.swapchain4 else { return };
        let xy = |x: f64, y: f64| [(x * 50_000.0).round() as u16, (y * 50_000.0).round() as u16];
        let meta = DXGI_HDR_METADATA_HDR10 {
            RedPrimary: xy(0.708, 0.292),
            GreenPrimary: xy(0.170, 0.797),
            BluePrimary: xy(0.131, 0.046),
            WhitePoint: xy(0.3127, 0.3290),
            MaxMasteringLuminance: (m.max_mastering * 10_000.0).round() as u32,
            MinMasteringLuminance: (m.min_mastering * 10_000.0).round() as u32,
            MaxContentLightLevel: m.max_cll.min(u16::MAX as u32) as u16,
            MaxFrameAverageLightLevel: m.max_fall.min(u16::MAX as u32) as u16,
        };
        let bytes = unsafe {
            std::slice::from_raw_parts(&meta as *const DXGI_HDR_METADATA_HDR10 as *const u8, std::mem::size_of::<DXGI_HDR_METADATA_HDR10>())
        };
        if let Err(e) = unsafe { sc4.SetHDRMetaData(DXGI_HDR_METADATA_TYPE_HDR10, Some(bytes)) } {
            log::warn!("métadonnées HDR10 : {e}");
        }
    }

    /// Le trait du bord haut a changé alors qu'aucune image ne vient (écran
    /// fixe) : l'image en place est redessinée, avec ou sans le trait. Aussi
    /// quand l'agrandissement change, ou que la fenêtre ne bouge plus.
    pub fn repaint(&mut self, hint: u32) {
        let settled = self.settles.is_some_and(|t| std::time::Instant::now() >= t);
        let enlarged = self.link.as_ref().is_some_and(|l| l.enlarge.turn() != self.enlarge_turn);
        if hint != self.hint || self.overlay.turn() != self.overlay_turn || settled || enlarged {
            self.redraw(hint);
        }
    }

    /// Redessine l'image en place (textures de la dernière image) à la
    /// taille de la fenêtre et la présente, sans attendre une image neuve :
    /// après un changement de taille ou du trait. Rien avant la première image.
    pub fn redraw(&mut self, hint: u32) {
        if self.planes.is_none() {
            return;
        }
        self.wait_ready();
        let lock = self.lock.clone();
        let painted = {
            let _held = lock.lock();
            self.encode(hint)
        };
        if painted {
            self.present();
        }
    }

    /// Synchro verticale : une image de plus peut partir sans que `Present`
    /// attende (jusqu'à 100 ms, sinon on présente quand même : fenêtre
    /// cachée ou couverte, qui ne consomme plus).
    fn wait_ready(&self) {
        if let (true, Some(h)) = (self.vsync, self.latency_wait.as_ref()) {
            unsafe { WaitForSingleObjectEx(h.0, 100, false) };
        }
    }

    /// Dessine l'image en place (textures de la dernière image) à la taille de
    /// la fenêtre, le trait du bord haut par-dessus (faux : rien à dessiner ou
    /// sur quoi dessiner). Appelé sous le verrou du contexte ; `present` suit,
    /// dehors.
    fn encode(&mut self, hint: u32) -> bool {
        let Some(planes) = self.planes.as_ref() else { return false };
        let (fw, fh) = (planes.width as f32, planes.height as f32);
        let (sw, sh) = (self.size.0 as f32, self.size.1 as f32);
        let scale = (sw / fw).min(sh / fh);
        let (vw, vh) = (fw * scale, fh * scale);
        let viewport = D3D11_VIEWPORT {
            TopLeftX: ((sw - vw) / 2.0).round(),
            TopLeftY: ((sh - vh) / 2.0).round(),
            Width: vw.round(),
            Height: vh.round(),
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        unsafe {
            let Some(rtv) = self.rtv.clone() else { return false };
            self.ctx.UpdateSubresource(&self.cbuf, 0, None, &self.params as *const _ as *const c_void, 0, 0);
            self.ctx.ClearRenderTargetView(&rtv, &[0.0, 0.0, 0.0, 1.0]);
            if !self.draw_enlarged(&rtv, viewport) {
                let Some(planes) = self.planes.as_ref() else { return false };
                self.ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
                self.ctx.RSSetViewports(Some(&[viewport]));
                self.bind_image(planes);
                self.ctx.Draw(3, 0);
            }
            self.draw_overlay(&rtv, viewport);
            if let (true, Some((hint_ps, hint_blend))) = (hint > 0, &self.hint_gpu) {
                self.draw_hint(hint_ps, hint_blend, hint, sw);
            }
            self.hint = hint;
        }
        true
    }

    /// L'image agrandie aux pixels de la fenêtre, si la règle le veut ; faux :
    /// à étirer, comme sans agrandissement. Sous le verrou du contexte.
    fn draw_enlarged(&mut self, rtv: &ID3D11RenderTargetView, at: D3D11_VIEWPORT) -> bool {
        let Some(link) = self.link.clone() else { return false };
        let enlarge: &Enlarge = &link.enlarge;
        self.enlarge_turn = enlarge.turn();
        self.settles = None;
        let Some(planes) = self.planes.as_ref() else { return false };
        let (from, to) = ((planes.width, planes.height), (at.Width as u32, at.Height as u32));
        let sharpness = match enlarge.picture(self.screen_id, self.snapshots, from, to) {
            Draw::Sharp(s) => s,
            draw => {
                match draw {
                    // Un peu plus tard que la règle : elle est alors sûre d'elle.
                    Draw::Wait(s) => self.settles = Some(std::time::Instant::now() + std::time::Duration::from_secs_f64(s + 0.002)),
                    _ => {
                        if let Some(u) = &mut self.upscaler {
                            u.rest();
                        }
                    }
                }
                return false;
            }
        };
        // Allumé en cours de session : les nuanceurs se compilent à côté, l'image reste étirée d'ici là.
        if self.upscaler.is_none() && !crate::upscaler::compiled() {
            self.settles = Some(std::time::Instant::now() + std::time::Duration::from_millis(30));
            return false;
        }
        if !self.prepare_upscaler(enlarge) {
            return false;
        }
        let (Some(up), Some(planes)) = (&mut self.upscaler, self.planes.as_ref()) else { return false };
        for ms in up.timer.answers(&self.ctx) {
            enlarge.drawn(ms);
        }
        if up.timer.is_silent() {
            enlarge.unavailable("la carte ne dit pas combien de temps elle dessine");
            return false;
        }
        let format = if self.hdr_chain { DXGI_FORMAT_R10G10B10A2_UNORM } else { DXGI_FORMAT_B8G8R8A8_UNORM };
        let target = match up.begin(from, to, format) {
            Ok(t) => t,
            Err(e) => {
                enlarge.unavailable(&e.to_string());
                return false;
            }
        };
        up.timer.start(&self.ctx);
        unsafe {
            self.ctx.OMSetRenderTargets(Some(&[Some(target)]), None);
            self.ctx.RSSetViewports(Some(&[viewport_at(0.0, 0.0, from.0 as f32, from.1 as f32)]));
        }
        bind_image(&self.ctx, &self.vs, &self.ps, &self.sampler, &self.cbuf, planes);
        unsafe { self.ctx.Draw(3, 0) };
        up.finish(&self.ctx, rtv, (at.TopLeftX, at.TopLeftY), sharpness);
        up.timer.stop(&self.ctx);
        // L'état que laisse l'image, pour ce qui se pose dessus.
        unsafe {
            self.ctx.PSSetShader(&self.ps, None);
            self.ctx.PSSetConstantBuffers(0, Some(&[Some(self.cbuf.clone())]));
        }
        true
    }

    /// Relie le tracé de l'image de cet écran : topologie, shaders, textures
    /// (tableau fixe, sans allocation), échantillonneur, constantes, sans
    /// mélange. Sous le verrou du contexte.
    unsafe fn bind_image(&self, planes: &Planes) {
        bind_image(&self.ctx, &self.vs, &self.ps, &self.sampler, &self.cbuf, planes);
    }

    /// Présente l'image tracée par `encode` (hors du verrou du contexte).
    fn present(&mut self) {
        let (interval, flags) = if self.vsync {
            (1, DXGI_PRESENT(0))
        } else if self.tearing {
            (0, DXGI_PRESENT_ALLOW_TEARING)
        } else {
            (0, DXGI_PRESENT(0))
        };
        let hr = unsafe { self.swapchain.Present(interval, flags) };
        if hr.is_err() {
            // Carte graphique perdue (pilote mis à jour, TDR, mise en veille…) :
            // le fil de l'image recrée la carte et ce rendu.
            if let Some(why) = device_lost(&self.device, hr) {
                if self.lost.is_none() {
                    log::error!("Present : carte graphique perdue ({why})");
                    self.lost = Some(why);
                }
            } else if !self.present_failed {
                log::error!("Present : {hr:?}");
                self.present_failed = true;
            }
        }
    }

    /// Suit ce que l'app trace dans cette image.
    pub fn follow(&mut self, overlay: Arc<Slot>, link: Arc<Link>) {
        self.overlay = overlay;
        self.overlay_turn = u64::MAX;
        // Au départ du fil de l'image, avant la première et hors du verrou de la carte : rien à préparer ensuite.
        if link.enlarge.is_on() {
            self.prepare_upscaler(&link.enlarge);
        }
        self.link = Some(link);
    }

    fn prepare_upscaler(&mut self, enlarge: &Enlarge) -> bool {
        if self.upscaler.is_none() {
            self.upscaler = Upscaler::new(&self.device).inspect_err(|e| enlarge.unavailable(&e.message())).ok();
        }
        self.upscaler.is_some()
    }

    /// Les surfaces de l'app, posées sur l'image déjà tracée : le verre, puis les témoins. Sans surface, rien
    /// ne se fait et rien n'est gardé sur la carte. L'état du contexte est remis comme l'image le laisse.
    fn draw_overlay(&mut self, rtv: &ID3D11RenderTargetView, image: D3D11_VIEWPORT) {
        let turn = self.overlay.turn();
        let now = self.overlay.get();
        if now.is_empty() {
            (self.overlay_turn, self.blurred) = (turn, None);
            self.layers.clear();
            return;
        }
        if self.overlay_gpu.is_none() && !self.overlay_failed {
            self.overlay_gpu = OverlayGpu::new(&self.device).inspect_err(|e| log::warn!("surfaces de l'app dans l'image : {e}")).ok();
            self.overlay_failed = self.overlay_gpu.is_none();
        }
        if self.overlay_failed {
            self.overlay_turn = turn;
            return;
        }
        if turn != self.overlay_turn {
            self.overlay_turn = turn;
            let kept = std::mem::take(&mut self.layers);
            for layer in now.layers() {
                let view = match kept.iter().find(|k| Arc::ptr_eq(&k.layer, layer)) {
                    Some(k) => Ok(k.view.clone()),
                    None => self.upload_layer(layer),
                };
                match view {
                    Ok(view) => self.layers.push(LayerGpu { layer: layer.clone(), view }),
                    Err(e) => log::warn!("témoins : {e}"),
                }
            }
        }
        if now.glass.is_empty() {
            self.blurred = None;
        } else if let Err(e) = self.draw_glass(rtv, image, &now.glass, now.blur) {
            log::warn!("verre des commandes : {e}");
        }
        let Some(gpu) = &self.overlay_gpu else { return };
        unsafe {
            self.ctx.OMSetBlendState(&gpu.blend, None, 0xFFFF_FFFF);
            self.ctx.PSSetShader(&gpu.layer, None);
            self.ctx.UpdateSubresource(&self.cbuf, 0, None, &self.params as *const _ as *const c_void, 0, 0);
            for l in &self.layers {
                let Some((x, y)) = l.layer.place(self.size) else { continue };
                self.ctx.PSSetShaderResources(0, Some(&[Some(l.view.clone())]));
                self.ctx.RSSetViewports(Some(&[viewport_at(x as f32, y as f32, l.layer.width as f32, l.layer.height as f32)]));
                self.ctx.Draw(3, 0);
            }
            self.ctx.PSSetShader(&self.ps, None);
            self.ctx.OMSetBlendState(None, None, 0xFFFF_FFFF);
        }
    }

    fn upload_layer(&self, l: &Layer) -> windows::core::Result<ID3D11ShaderResourceView> {
        let t = self.texture(l.width, l.height, DXGI_FORMAT_R8G8B8A8_UNORM)?;
        unsafe { self.ctx.UpdateSubresource(&t, 0, None, l.pixels.as_ptr() as *const c_void, l.width * 4, 0) };
        self.view(&t, DXGI_FORMAT_R8G8B8A8_UNORM)
    }

    /// Le verre : l'image de l'ordinateur retracée en petit, floutée dans un sens puis dans l'autre, posée à la
    /// forme de chaque surface. Quelques tracés de plus par image, seulement barre ouverte.
    fn draw_glass(&mut self, rtv: &ID3D11RenderTargetView, image: D3D11_VIEWPORT, glass: &[Glass], blur: f32) -> windows::core::Result<()> {
        let step = (blur / GLASS_STEP).round().max(2.0);
        let size = ((self.size.0 as f32 / step).ceil() as u32, (self.size.1 as f32 / step).ceil() as u32);
        if self.blurred.as_ref().is_none_or(|b| b.size != size || b.hdr != self.hdr_chain) {
            let format = if self.hdr_chain { DXGI_FORMAT_R10G10B10A2_UNORM } else { DXGI_FORMAT_B8G8R8A8_UNORM };
            let target = || {
                let t = self.texture_with(size.0, size.1, format, (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32)?;
                let mut rtv = None;
                unsafe { self.device.CreateRenderTargetView(&t, None, Some(&mut rtv))? };
                Ok::<_, windows::core::Error>((rtv.unwrap(), self.view(&t, format)?))
            };
            self.blurred = Some(Blurred { size, hdr: self.hdr_chain, targets: [target()?, target()?] });
        }
        let (Some(b), Some(gpu), Some(planes)) = (&self.blurred, &self.overlay_gpu, &self.planes) else { return Ok(()) };
        let (w, h) = (size.0 as f32, size.1 as f32);
        let put = |p: &Params| unsafe { self.ctx.UpdateSubresource(&self.cbuf, 0, None, p as *const _ as *const c_void, 0, 0) };
        let none: [Option<ID3D11ShaderResourceView>; 3] = [None, None, None];
        unsafe {
            // L'image, en petit, à la même place.
            self.ctx.ClearRenderTargetView(&b.targets[0].0, &[0.0, 0.0, 0.0, 1.0]);
            self.ctx.OMSetRenderTargets(Some(&[Some(b.targets[0].0.clone())]), None);
            self.ctx.RSSetViewports(Some(&[viewport_at(image.TopLeftX / step, image.TopLeftY / step, image.Width / step, image.Height / step)]));
            self.bind_image(planes);
            self.ctx.Draw(3, 0);
            // Le flou, dans un sens puis dans l'autre.
            self.ctx.PSSetShader(&gpu.blur, None);
            self.ctx.RSSetViewports(Some(&[viewport_at(0.0, 0.0, w, h)]));
            for (from, to, dir) in [(0, 1, [1.0 / w, 0.0]), (1, 0, [0.0, 1.0 / h])] {
                put(&Params { hint_px: dir, ..self.params });
                self.ctx.PSSetShaderResources(0, Some(&none));
                self.ctx.OMSetRenderTargets(Some(&[Some(b.targets[to].0.clone())]), None);
                self.ctx.PSSetShaderResources(0, Some(&[Some(b.targets[from].1.clone())]));
                self.ctx.Draw(3, 0);
            }
            // Chaque surface, à sa forme.
            self.ctx.PSSetShaderResources(0, Some(&none));
            self.ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            self.ctx.OMSetBlendState(&gpu.blend, None, 0xFFFF_FFFF);
            self.ctx.PSSetShader(&gpu.glass, None);
            self.ctx.PSSetShaderResources(0, Some(&[Some(b.targets[0].1.clone())]));
            for g in glass {
                put(&Params { hint_px: [g.width, g.height], pad: g.cut, area: [g.x, g.y, w * step, h * step], corners: g.radii, ..self.params });
                self.ctx.RSSetViewports(Some(&[viewport_at(g.x, g.y, g.width, g.height)]));
                self.ctx.Draw(3, 0);
            }
            self.ctx.PSSetShaderResources(0, Some(&none));
            self.ctx.PSSetShader(&self.ps, None);
            self.ctx.OMSetBlendState(None, None, 0xFFFF_FFFF);
        }
        Ok(())
    }

    /// Le trait du bord haut : 220 × 3 points et leur filet (`hint` : échelle de
    /// l'écran en centièmes), centré en haut de la fenêtre, posée sur l'image
    /// déjà tracée. L'état du contexte est remis comme l'image le laisse (le
    /// tracé de l'aperçu, qui suit, en part).
    unsafe fn draw_hint(&self, hint_ps: &ID3D11PixelShader, hint_blend: &ID3D11BlendState, hint: u32, width: f32) {
        let k = hint as f32 / 100.0;
        let (w, h) = ((HINT_WIDTH * k).round().max(1.0), (HINT_HEIGHT * k).round().max(1.0));
        let viewport = D3D11_VIEWPORT {
            TopLeftX: ((width - w) / 2.0).round(),
            TopLeftY: 0.0,
            Width: w,
            Height: h,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        let params = Params { hint_px: [w, h], pad: k.round().max(1.0), ..self.params };
        unsafe {
            self.ctx.UpdateSubresource(&self.cbuf, 0, None, &params as *const _ as *const c_void, 0, 0);
            self.ctx.OMSetBlendState(hint_blend, None, 0xFFFF_FFFF);
            self.ctx.PSSetShader(hint_ps, None);
            self.ctx.RSSetViewports(Some(&[viewport]));
            self.ctx.Draw(3, 0);
            self.ctx.PSSetShader(&self.ps, None);
            self.ctx.OMSetBlendState(None, None, 0xFFFF_FFFF);
        }
    }

    /// Toutes les 2 s, l'image redessinée en petit dans une texture à part
    /// (un tracé de plus, sans attente) : la dernière servira à l'accueil.
    fn snapshot(&mut self, fw: u32, fh: u32) {
        if !self.snapshots || self.last_snap.is_some_and(|t| t.elapsed().as_secs() < 2) || fw == 0 || fh == 0 {
            return;
        }
        self.last_snap = Some(std::time::Instant::now());
        let w = SNAP_WIDTH.min(fw);
        let h = ((fh as u64 * w as u64 / fw as u64) as u32 / 2 * 2).max(2);
        if self.snap.as_ref().is_none_or(|s| s.2 != w || s.3 != h) {
            let made = (|| unsafe {
                let t = self.texture_with(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_RENDER_TARGET.0 as u32)?;
                let mut rtv = None;
                self.device.CreateRenderTargetView(&t, None, Some(&mut rtv))?;
                Ok::<_, windows::core::Error>((t, rtv.unwrap()))
            })();
            match made {
                Ok((t, rtv)) => self.snap = Some((t, rtv, w, h)),
                Err(_) => return,
            }
        }
        let Some((_, rtv, w, h)) = &self.snap else { return };
        let Some(planes) = self.planes.as_ref() else { return };
        let viewport = D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: *w as f32, Height: *h as f32, MinDepth: 0.0, MaxDepth: 1.0 };
        unsafe {
            // Une image HDR est gardée ramenée au SDR (l'accueil est en SDR).
            let mut p = self.params;
            if self.output != Output::Sdr {
                p.set_tone(&hdr::tone(Output::PqToSdr, hdr::content_peak(self.stream_hdr.max_cll, self.stream_hdr.mastering_max), None));
            }
            self.ctx.UpdateSubresource(&self.cbuf, 0, None, &p as *const _ as *const c_void, 0, 0);
            // Tout le pipeline de cet écran : le verrou du contexte a été
            // relâché depuis `encode`, un autre écran de la session a pu
            // relier les siens (ou faire `ClearState`).
            self.bind_image(planes);
            self.ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
            self.ctx.RSSetViewports(Some(&[viewport]));
            self.ctx.Draw(3, 0);
        }
    }

    /// Dernière image gardée, en BGRA (lue une fois, à la fin de la session).
    /// La chaîne d'échange, pour la garder au-delà de ce moteur.
    pub fn chain(&self) -> IDXGISwapChain1 {
        self.swapchain.clone()
    }

    pub fn take_snapshot(&mut self) -> Option<(Vec<u8>, u32, u32)> {
        let (tex, _, w, h) = self.snap.take()?;
        let lock = self.lock.clone();
        let _held = lock.lock();
        unsafe {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..Default::default()
            };
            let mut staging = None;
            self.device.CreateTexture2D(&desc, None, Some(&mut staging)).ok()?;
            let staging = staging?;
            self.ctx.CopyResource(&staging, &tex);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut map)).ok()?;
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h as usize {
                let row = std::slice::from_raw_parts((map.pData as *const u8).add(y * map.RowPitch as usize), w as usize * 4);
                out.extend_from_slice(row);
            }
            self.ctx.Unmap(&staging, 0);
            Some((out, w, h))
        }
    }
}

fn bind_image(ctx: &ID3D11DeviceContext, vs: &ID3D11VertexShader, ps: &ID3D11PixelShader, sampler: &ID3D11SamplerState, cbuf: &ID3D11Buffer, planes: &Planes) {
    unsafe {
        ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        ctx.VSSetShader(vs, None);
        ctx.PSSetShader(ps, None);
        let mut views: [Option<ID3D11ShaderResourceView>; 3] = [None, None, None];
        for (slot, v) in views.iter_mut().zip(planes.views.iter()) {
            *slot = Some(v.clone());
        }
        ctx.PSSetShaderResources(0, Some(&views[..planes.views.len().min(3)]));
        ctx.PSSetSamplers(0, Some(&[Some(sampler.clone())]));
        ctx.PSSetConstantBuffers(0, Some(&[Some(cbuf.clone())]));
        ctx.OMSetBlendState(None, None, 0xFFFF_FFFF);
    }
}

pub(crate) fn viewport_at(x: f32, y: f32, width: f32, height: f32) -> D3D11_VIEWPORT {
    D3D11_VIEWPORT { TopLeftX: x, TopLeftY: y, Width: width, Height: height, MinDepth: 0.0, MaxDepth: 1.0 }
}

/// Rectangle occupé par l'image dans la fenêtre (mêmes proportions que le
/// rendu), pour ramener la souris aux pixels de l'ordinateur.
pub fn video_rect(client: (u32, u32), host: (u32, u32)) -> RECT {
    let (cw, ch) = (client.0 as f32, client.1 as f32);
    let (hw, hh) = (host.0.max(1) as f32, host.1.max(1) as f32);
    let scale = (cw / hw).min(ch / hh);
    let (vw, vh) = ((hw * scale).round(), (hh * scale).round());
    let left = ((cw - vw) / 2.0).round() as i32;
    let top = ((ch - vh) / 2.0).round() as i32;
    RECT { left, top, right: left + vw as i32, bottom: top + vh as i32 }
}
