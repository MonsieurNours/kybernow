//! Ce que le décodeur de l'image (`video`) et la sortie du son (`audio`)
//! demandent à ce qu'ils affichent : une session d'ordinateur (Kyber,
//! `session::Shared`) ou une partie sur console PlayStation
//! (`playstation::Host`). Les mêmes MediaCodec et AAudio servent les deux.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use kybernow_core::audio::AudioEngine;
use kybernow_core::decoder::{Fallback, Ladder};
use kybernow_core::enlarge::Enlarge;
use jni::objects::JValue;
use ndk::native_window::NativeWindow;

use crate::gate::{SurfaceGate, RELEASE_TIMEOUT};
use crate::jvm::Listener;
use crate::video::Msg;

/// La surface d'une session ou d'une partie, et le fil de l'image à prévenir
/// quand elle change.
#[derive(Default)]
pub struct SurfaceSlot {
    window: Mutex<Option<NativeWindow>>,
    gate: SurfaceGate,
    video_tx: Mutex<Option<Sender<Msg>>>,
}

impl SurfaceSlot {
    pub fn new(window: Option<NativeWindow>) -> Self {
        Self { window: Mutex::new(window), ..Default::default() }
    }

    pub fn window(&self) -> Option<NativeWindow> {
        self.window.lock().unwrap().clone()
    }

    pub fn gate(&self) -> &SurfaceGate {
        &self.gate
    }

    pub fn set_video_tx(&self, tx: Sender<Msg>) {
        *self.video_tx.lock().unwrap() = Some(tx);
    }

    /// Nouvelle surface, ou surface retirée (`None`, `surfaceDestroyed`) :
    /// dans ce cas, on attend (250 ms au plus) que le fil de l'image l'ait
    /// lâchée, pour qu'Android la reprenne sans qu'on y écrive encore (AND-04).
    pub fn set(&self, window: Option<NativeWindow>) {
        let gone = window.is_none();
        log::info!("image : surface {}", if gone { "retirée" } else { "posée" });
        let generation = {
            let mut w = self.window.lock().unwrap();
            *w = window;
            self.gate.bump()
        };
        let sent = self.video_tx.lock().unwrap().as_ref().is_some_and(|tx| tx.send(Msg::Surface).is_ok());
        if gone && sent && !self.gate.wait_released(generation, RELEASE_TIMEOUT) {
            log::warn!("image : la surface retirée était encore utilisée après {} ms", RELEASE_TIMEOUT.as_millis());
        }
    }
}

pub trait MediaHost: Send + Sync + 'static {
    /// L'objet Kotlin qui reçoit `onDecoder`, `onVideoSize`, `onAudioOutput`.
    fn listener(&self) -> &Listener;
    /// Un décodeur est ouvert : son nom, pour les Statistiques.
    fn decoder_opened(&self, name: &str) {
        self.listener().with(|env, obj| {
            let n = env.new_string(name)?;
            env.call_method(obj, "onDecoder", "(Ljava/lang/String;)V", &[JValue::Object(&n)]).map(|_| ())
        });
    }
    /// L'image a cette taille : la `SurfaceView` prend ses proportions.
    fn video_sized(&self, w: u32, h: u32) {
        self.listener().void("onVideoSize", "(II)V", &[JValue::Int(w as i32), JValue::Int(h as i32)]);
    }
    /// La surface de la `SurfaceView` (nulle en arrière-plan).
    fn window(&self) -> Option<NativeWindow>;
    /// Taille du décodeur au départ.
    fn video_size(&self) -> (u32, u32);
    /// Durée d'une image de l'écran de l'appareil (instant d'affichage estimé).
    fn frame_period_micros(&self) -> i64;
    /// Le fil du décodeur (la surface qui change lui est annoncée).
    fn set_video_tx(&self, tx: Sender<Msg>);
    /// Les changements de surface, numérotés : le fil de l'image dit quand il a lâché l'ancienne.
    fn surface_gate(&self) -> &SurfaceGate;
    /// L'image est en HDR10 (BT.2020, PQ) : dit au décodeur.
    fn hdr(&self) -> bool {
        false
    }
    /// Les valeurs HDR de l'écran de l'appareil (métadonnées HDR10 de
    /// secours, si le flux n'a pas les siennes) ; `None` : rien à donner.
    fn hdr_luminance(&self) -> Option<kybernow_core::profile::HdrLuminance> {
        None
    }
    /// L'agrandissement de la session et la taille de l'image à l'écran, en
    /// pixels (docs/agrandissement.md) ; `None` : jamais ici (une console).
    fn enlarge(&self) -> Option<(&Enlarge, (u32, u32))> {
        None
    }
    /// Octets d'une image reçue (mesures).
    fn received_bytes(&self, _n: usize) {}
    /// Trou dans le flux (mesures).
    fn hole(&self) {}
    /// Le format que la session demande (`Codec::fourcc` ; 0 : inconnu), que
    /// le décodeur ouvre d'office si Kyber ne l'annonce pas.
    fn wanted(&self) -> u32 {
        0
    }
    /// Le décodeur a besoin d'une image clé (surface refaite, décodeur ouvert sans image clé).
    fn request_keyframe(&self);
    /// Le décodeur a perdu sa référence : une image clé est attendue.
    fn keyframe_lost(&self);
    /// Le décodeur a retrouvé une image clé.
    fn keyframe_recovered(&self);
    /// Le décodeur PyroWave ne s'ouvre pas sur cet appareil : l'image repart
    /// dans le format de repli, pour la session (`Session::pyrowave_failed`).
    /// Rien pour une partie sur console (jamais de PyroWave).
    fn pyrowave_failed(&self) {}
    /// Les paliers d'ouverture du décodeur de cette session (`decoder::Ladder`
    /// du cœur), gardés d'un flux à l'autre.
    fn ladder(&self) -> &Mutex<Ladder>;
    /// Le décodeur n'affiche rien, une autre ouverture est essayée ;
    /// `decoded_before` : l'appareil a déjà affiché ce format
    /// (`Ladder::decoded_before`).
    fn decoder_retrying(&self, _decoded_before: bool) {}
    /// L'image est à relancer dans ce format ou cette définition. Jamais pour
    /// une partie sur console (`Ability` vide).
    fn decoder_fallback(&self, _fallback: Fallback) {}
    /// Plus aucun décodeur à essayer : la session ou la partie finit.
    fn decoder_failed(&self, decoded_before: bool);
    /// Taille des images décodées.
    fn decoded_size(&self, _w: u32, _h: u32) {}
    /// Image décodée écartée (une plus récente est montrée).
    fn skipped(&self, _pts: u64) {}
    /// Image montrée : reçue à `received`, décodée à `decoded`, à l'écran vers `shown` (µs).
    fn frame_displayed(&self, _pts: u64, _received: i64, _decoded: i64, _shown: i64) {}
    /// Le moteur de son vient d'être créé (son coupé, mesures).
    fn audio_engine(&self, _engine: &Arc<AudioEngine>) {}
}
