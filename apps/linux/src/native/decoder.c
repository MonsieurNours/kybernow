// Décodage de l'image par FFmpeg : un décodeur matériel quand la machine en a
// un pour le format (VA-API sur PC ; sur le Raspberry Pi, les décodeurs V4L2 de
// la puce : HEVC par rpivid ou rpi-hevc-dec, API « request », et H.264 par bcm2835-codec, M2M),
// sinon le processeur. Une interface C réduite, appelée depuis Rust
// (src/device/video.rs), pour ne pas dépendre de la disposition des
// structures de FFmpeg côté Rust.
//
// Les images VA-API et DRM (Pi) sont recopiées en NV12 dans la mémoire du
// processeur (av_hwframe_transfer_data ; sur le Pi, le format en colonnes
// « SAND » du décodeur y devient linéaire) puis montrées par SDL : une copie par
// image, négligeable à la taille du Steam Deck.
//
// HDR (HEVC Main 10, AV1 10 bits) : les images 10 bits sortent telles quelles,
// P010 (VA-API) ou yuv420p10le (processeur), avec ce que le flux dit de sa
// couleur (PQ, BT.2020) et ses métadonnées HDR10 (écran de matriçage, MaxCLL,
// MaxFALL), pour le rendu HDR de l'app (src/native/hdr_gl.c).
//
// 4:4:4 (en option, HEVC) : SDL n'a pas de texture YUV 4:4:4 ; les images sont
// converties ici en BGRA (virgule fixe, sur quelques fils), sur le fil du
// décodeur, et montrées telles quelles.
//
// KN_V4L2_REQUEST (build.rs, quand build.sh compile le FFmpeg de Raspberry Pi,
// --rpi) : le hwaccel hevc_v4l2request existe, avec un périphérique DRM.

#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <fcntl.h>
#include <unistd.h>
#include <stdlib.h>
#include <pthread.h>

#include <libavcodec/avcodec.h>
#include <libavutil/hwcontext.h>
#include <libavutil/pixdesc.h>
#include <libavutil/error.h>
#include <libavutil/log.h>
#include <libavutil/mastering_display_metadata.h>

#include <va/va.h>
#include <va/va_drm.h>

#define KN_FMT_NONE 0
#define KN_FMT_NV12 1
#define KN_FMT_I420 2
#define KN_FMT_BGRA 3
// 10 bits : P010 (deux plans, valeurs dans les bits de poids fort) et
// yuv420p10le (trois plans, bits de poids faible).
#define KN_FMT_P010 4
#define KN_FMT_I010 5

// Décodeur matériel demandé : aucun, VA-API, V4L2 (Raspberry Pi).
#define KN_HW_NONE 0
#define KN_HW_VAAPI 1
#define KN_HW_V4L2 2

typedef struct kn_frame {
    int width, height, format;
    uint8_t *data[3];
    int linesize[3];
    int64_t pts;
    // 1 : BT.709, 0 : BT.601 ; 1 : plage complète.
    int bt709, full_range;
    // 1 : courbe PQ (SMPTE ST 2084) ; 1 : primaires BT.2020.
    int pq, bt2020;
    // Métadonnées HDR10 de l'image (cd/m² ; 0 : absentes).
    float mastering_min, mastering_max, max_cll, max_fall;
} kn_frame;

typedef struct kn_decoder {
    AVCodecContext *ctx;
    AVBufferRef *hw;
    AVPacket *pkt;
    AVFrame *frame, *sw, *out;
    int hw_active;
    // Le format d'image du décodeur matériel (VAAPI, DRM_PRIME), ou NONE.
    enum AVPixelFormat hw_fmt;
    char name[64];
    // Image 4:4:4 convertie en BGRA.
    uint8_t *rgb;
    size_t rgb_size;
    // Images sorties du décodeur depuis l'ouverture (recopiées de la carte comprises) : le test de décodage du
    // profil Auto (src/device/autotest.rs) compte ainsi celles que `kn_decoder_receive` ne rend pas une à une.
    int64_t frames;
} kn_decoder;

// ---- 4:4:4 → BGRA --------------------------------------------------------

typedef struct kn_conv {
    const uint8_t *y, *u, *v;
    int ys, us, vs;     // pas de ligne
    int step;           // pas d'un pixel (1 : plans séparés, 4 : VUYX)
    uint8_t *out;
    int out_stride, width, y0, y1;
    int cy, crv, cgu, cgv, cbu, yoff; // coefficients × 2^14
} kn_conv;

static inline uint8_t clamp8(int v) { return v < 0 ? 0 : v > 255 ? 255 : (uint8_t)v; }

static void *conv_rows(void *arg) {
    kn_conv *c = arg;
    const int step = c->step;
    for (int row = c->y0; row < c->y1; row++) {
        const uint8_t *py = c->y + (size_t)row * c->ys;
        const uint8_t *pu = c->u + (size_t)row * c->us;
        const uint8_t *pv = c->v + (size_t)row * c->vs;
        uint8_t *o = c->out + (size_t)row * c->out_stride;
        for (int x = 0; x < c->width; x++) {
            int yy = (py[x * step] - c->yoff) * c->cy + (1 << 13);
            int uu = pu[x * step] - 128, vv = pv[x * step] - 128;
            o[4 * x + 0] = clamp8((yy + c->cbu * uu) >> 14);
            o[4 * x + 1] = clamp8((yy - c->cgu * uu - c->cgv * vv) >> 14);
            o[4 * x + 2] = clamp8((yy + c->crv * vv) >> 14);
            o[4 * x + 3] = 255;
        }
    }
    return NULL;
}

// Un groupe de 3 fils, créé une fois pour tout le processus (plus de création et d'attente de fils à chaque
// image 4:4:4, LINAPP-34). Un travail à la fois (plusieurs décodeurs : chacun son tour) ; le fil appelant
// fait la première part. Sans fil (création refusée), tout se fait sur le fil appelant.
#define KN_POOL 3
static struct {
    pthread_once_t once;
    pthread_mutex_t job_lock;   // un travail à la fois
    pthread_mutex_t m;
    pthread_cond_t go, done;
    kn_conv *parts;             // parts[1..n-1] pour les fils
    int n, generation, pending, workers;
} s_pool = { .once = PTHREAD_ONCE_INIT, .job_lock = PTHREAD_MUTEX_INITIALIZER, .m = PTHREAD_MUTEX_INITIALIZER,
             .go = PTHREAD_COND_INITIALIZER, .done = PTHREAD_COND_INITIALIZER };

static void *pool_worker(void *arg) {
    int me = (int)(intptr_t)arg; // 1..KN_POOL
    int seen = 0;
    pthread_mutex_lock(&s_pool.m);
    for (;;) {
        while (s_pool.generation == seen) pthread_cond_wait(&s_pool.go, &s_pool.m);
        seen = s_pool.generation;
        if (me < s_pool.n) {
            kn_conv *part = &s_pool.parts[me];
            pthread_mutex_unlock(&s_pool.m);
            conv_rows(part);
            pthread_mutex_lock(&s_pool.m);
            if (--s_pool.pending == 0) pthread_cond_signal(&s_pool.done);
        }
    }
    return NULL;
}

static void pool_start(void) {
    for (int i = 1; i <= KN_POOL; i++) {
        pthread_t t;
        if (pthread_create(&t, NULL, pool_worker, (void *)(intptr_t)i) != 0) break;
        pthread_detach(t);
        s_pool.workers++;
    }
}

static int pool_size(void) {
    pthread_once(&s_pool.once, pool_start);
    long ncpu = sysconf(_SC_NPROCESSORS_ONLN);
    int n = ncpu > 4 ? 4 : ncpu < 1 ? 1 : (int)ncpu;
    return n > s_pool.workers + 1 ? s_pool.workers + 1 : n;
}

static void pool_run(kn_conv *parts, int n) {
    if (n <= 1) { conv_rows(&parts[0]); return; }
    pthread_mutex_lock(&s_pool.job_lock);
    pthread_mutex_lock(&s_pool.m);
    s_pool.parts = parts;
    s_pool.n = n;
    s_pool.pending = n - 1;
    s_pool.generation++;
    pthread_cond_broadcast(&s_pool.go);
    pthread_mutex_unlock(&s_pool.m);
    conv_rows(&parts[0]);
    pthread_mutex_lock(&s_pool.m);
    while (s_pool.pending > 0) pthread_cond_wait(&s_pool.done, &s_pool.m);
    pthread_mutex_unlock(&s_pool.m);
    pthread_mutex_unlock(&s_pool.job_lock);
}

// Convertit en BGRA, sur quelques fils : BT.709 ou BT.601, plage limitée ou complète.
static void convert444(const kn_conv *src, int width, int height, int bt709, int full, uint8_t *out, int out_stride) {
    kn_conv base = *src;
    double kr = bt709 ? 0.2126 : 0.299, kb = bt709 ? 0.0722 : 0.114, kg = 1.0 - kr - kb;
    double ys = full ? 1.0 : 255.0 / 219.0, cs = full ? 1.0 : 255.0 / 224.0;
    double rv = 2.0 * (1.0 - kr) * cs, bu = 2.0 * (1.0 - kb) * cs;
    double gu = bu * kb / kg, gv = rv * kr / kg;
    base.cy = (int)(ys * 16384 + 0.5);
    base.crv = (int)(rv * 16384 + 0.5);
    base.cbu = (int)(bu * 16384 + 0.5);
    base.cgu = (int)(gu * 16384 + 0.5);
    base.cgv = (int)(gv * 16384 + 0.5);
    base.yoff = full ? 0 : 16;
    base.out = out;
    base.out_stride = out_stride;
    base.width = width;
    int n = pool_size();
    if ((size_t)width * height < 640 * 480) n = 1;
    kn_conv parts[4];
    for (int i = 0; i < n; i++) {
        parts[i] = base;
        parts[i].y0 = height * i / n;
        parts[i].y1 = height * (i + 1) / n;
    }
    pool_run(parts, n);
}

// Convertit l'image 4:4:4 `f` dans d->rgb. 0 : fait, < 0 : format inconnu.
static int to_bgra(kn_decoder *d, const AVFrame *f, int bt709, int full) {
    kn_conv base = {0};
    switch (f->format) {
    case AV_PIX_FMT_YUV444P:
    case AV_PIX_FMT_YUVJ444P:
        base.y = f->data[0]; base.u = f->data[1]; base.v = f->data[2];
        base.ys = f->linesize[0]; base.us = f->linesize[1]; base.vs = f->linesize[2];
        base.step = 1;
        break;
    case AV_PIX_FMT_VUYX:
    case AV_PIX_FMT_VUYA:
        base.v = f->data[0]; base.u = f->data[0] + 1; base.y = f->data[0] + 2;
        base.ys = base.us = base.vs = f->linesize[0];
        base.step = 4;
        break;
    default:
        return -1;
    }
    size_t need = (size_t)f->width * f->height * 4;
    if (d->rgb_size < need) {
        free(d->rgb);
        d->rgb = malloc(need);
        d->rgb_size = d->rgb ? need : 0;
        if (!d->rgb) return -1;
    }
    convert444(&base, f->width, f->height, bt709, full, d->rgb, f->width * 4);
    return 0;
}

// Une image 4:4:4 en trois plans 8 bits (PyroWave, src/native/pyrowave.c) en BGRA.
void kn_yuv444_to_bgra(const uint8_t *y, const uint8_t *u, const uint8_t *v, int stride, int width, int height,
                       int bt709, int full, uint8_t *out, int out_stride) {
    kn_conv base = {0};
    base.y = y; base.u = u; base.v = v;
    base.ys = base.us = base.vs = stride;
    base.step = 1;
    convert444(&base, width, height, bt709, full, out, out_stride);
}

// Le format que FFmpeg propose : celui du décodeur matériel s'il est là,
// sinon le premier format logiciel.
static enum AVPixelFormat get_format(AVCodecContext *ctx, const enum AVPixelFormat *fmts) {
    kn_decoder *d = ctx->opaque;
    if (d->hw && d->hw_fmt != AV_PIX_FMT_NONE) {
        for (const enum AVPixelFormat *p = fmts; *p != AV_PIX_FMT_NONE; p++) {
            if (*p == d->hw_fmt) {
                d->hw_active = 1;
                return *p;
            }
        }
    }
    d->hw_active = 0;
    for (const enum AVPixelFormat *p = fmts; *p != AV_PIX_FMT_NONE; p++) {
        const AVPixFmtDescriptor *desc = av_pix_fmt_desc_get(*p);
        if (desc && !(desc->flags & AV_PIX_FMT_FLAG_HWACCEL)) return *p;
    }
    return fmts[0];
}

static void set_err(char *err, int len, const char *what, int code) {
    if (!err || len <= 0) return;
    char buf[AV_ERROR_MAX_STRING_SIZE] = {0};
    if (code) av_strerror(code, buf, sizeof buf);
    snprintf(err, len, "%s%s%s", what, code ? " : " : "", buf);
}

void kn_log_quiet(void) { av_log_set_level(AV_LOG_ERROR); }

// Le périphérique DRM du Pi pour le hwaccel V4L2 request : la première carte qui s'ouvre.
#ifdef KN_V4L2_REQUEST
static int open_drm_device(AVBufferRef **hw) {
    int r = AVERROR(ENOENT);
    for (int card = 0; card < 4; card++) {
        char path[32];
        snprintf(path, sizeof path, "/dev/dri/card%d", card);
        if (access(path, R_OK) != 0) continue;
        r = av_hwdevice_ctx_create(hw, AV_HWDEVICE_TYPE_DRM, path, NULL, 0);
        if (r >= 0) return 0;
    }
    return r;
}
#endif

// codec : 0 H.264, 1 HEVC, 2 AV1. hw : KN_HW_NONE, KN_HW_VAAPI ou KN_HW_V4L2.
kn_decoder *kn_decoder_open(int codec, int hw, int threads, char *err, int errlen) {
    enum AVCodecID id = codec == 1 ? AV_CODEC_ID_HEVC : codec == 2 ? AV_CODEC_ID_AV1 : AV_CODEC_ID_H264;
    const AVCodec *c = NULL;
    kn_decoder *d = calloc(1, sizeof *d);
    if (!d) return NULL;
    d->hw_fmt = AV_PIX_FMT_NONE;
    int m2m = 0;
    if (hw == KN_HW_V4L2) {
        if (codec == 0) {
            // H.264 par bcm2835-codec : un décodeur à part (M2M), images en mémoire.
            c = avcodec_find_decoder_by_name("h264_v4l2m2m");
            if (!c) { set_err(err, errlen, "décodeur H.264 V4L2 absent de FFmpeg", 0); free(d); return NULL; }
            m2m = 1;
        } else if (codec == 1) {
#ifdef KN_V4L2_REQUEST
            int r = open_drm_device(&d->hw);
            if (r < 0) { set_err(err, errlen, "périphérique DRM pour le décodeur HEVC du Pi", r); d->hw = NULL; free(d); return NULL; }
            d->hw_fmt = AV_PIX_FMT_DRM_PRIME;
#else
            set_err(err, errlen, "HEVC V4L2 request absent de cette compilation", 0);
            free(d);
            return NULL;
#endif
        } else {
            set_err(err, errlen, "AV1 : rien ne le décode sur le Pi", 0);
            free(d);
            return NULL;
        }
    } else if (hw == KN_HW_VAAPI) {
        int r = av_hwdevice_ctx_create(&d->hw, AV_HWDEVICE_TYPE_VAAPI, NULL, NULL, 0);
        if (r < 0) { d->hw = NULL; if (codec == 2) { set_err(err, errlen, "VA-API indisponible", r); free(d); return NULL; } }
        if (d->hw) d->hw_fmt = AV_PIX_FMT_VAAPI;
    }
    if (!c) c = avcodec_find_decoder(id);
    if (!c) { set_err(err, errlen, "décodeur absent de FFmpeg", 0); av_buffer_unref(&d->hw); free(d); return NULL; }
    if (codec == 2 && !d->hw) { set_err(err, errlen, "AV1 sans décodeur matériel", 0); free(d); return NULL; }
    d->ctx = avcodec_alloc_context3(c);
    d->ctx->opaque = d;
    d->ctx->get_format = get_format;
    d->ctx->flags |= AV_CODEC_FLAG_LOW_DELAY;
    d->ctx->flags2 |= AV_CODEC_FLAG2_FAST;
    if (d->hw) {
        d->ctx->hw_device_ctx = av_buffer_ref(d->hw);
        d->ctx->thread_count = 1;
    } else if (m2m) {
        d->ctx->thread_count = 1;
    } else {
        // Fils par tranches seulement : les fils par image ajoutent une image de retard chacun.
        d->ctx->thread_type = FF_THREAD_SLICE;
        d->ctx->thread_count = threads > 0 ? threads : 4;
    }
    int r = avcodec_open2(d->ctx, c, NULL);
    if (r < 0) {
        set_err(err, errlen, "ouverture du décodeur", r);
        avcodec_free_context(&d->ctx);
        av_buffer_unref(&d->hw);
        free(d);
        return NULL;
    }
    if (m2m) d->hw_active = 1;
    d->pkt = av_packet_alloc();
    d->frame = av_frame_alloc();
    d->sw = av_frame_alloc();
    const char *who = (hw == KN_HW_V4L2) ? "Pi" : d->hw ? "VA-API" : "CPU";
    snprintf(d->name, sizeof d->name, "%s %s", who, codec == 1 ? "HEVC" : codec == 2 ? "AV1" : "H.264");
    return d;
}

const char *kn_decoder_name(kn_decoder *d) {
    // Le décodeur matériel refusé par FFmpeg pour ce flux (format de pixel connu après la première image) :
    // le processeur décode. Le nom est refait en entier (« Pi HEVC » ne devient pas « CPUHEVC »).
    if (d->hw && !d->hw_active && d->ctx->pix_fmt != AV_PIX_FMT_NONE && d->ctx->pix_fmt != d->hw_fmt && strncmp(d->name, "CPU ", 4) != 0) {
        const char *codec = strchr(d->name, ' ');
        char rest[sizeof d->name];
        snprintf(rest, sizeof rest, "%s", codec ? codec + 1 : "");
        snprintf(d->name, sizeof d->name, "CPU %s", rest);
    }
    return d->name;
}

int kn_decoder_is_hw(kn_decoder *d) { return d->hw_active; }

// Images sorties du décodeur depuis son ouverture.
int64_t kn_decoder_frames(kn_decoder *d) { return d->frames; }

#define KN_SEND_AGAIN 1

// Un paquet fait de deux parties (les paramètres devant une image clé, puis l'image) : copiées une seule
// fois, dans le paquet de FFmpeg (plus de concaténation côté Rust, LINAPP-32).
int kn_decoder_send_parts(kn_decoder *d, const uint8_t *head, int head_len, const uint8_t *data, int len, int64_t pts) {
    av_packet_unref(d->pkt);
    int r = av_new_packet(d->pkt, head_len + len);
    if (r < 0) return r;
    if (head_len > 0) memcpy(d->pkt->data, head, head_len);
    memcpy(d->pkt->data + head_len, data, len);
    d->pkt->pts = pts;
    r = avcodec_send_packet(d->ctx, d->pkt);
    // Tampons d'entrée pleins (h264_v4l2m2m du Pi) : le paquet n'est pas pris. L'appelant sort les images
    // prêtes (kn_decoder_receive) puis renvoie le même paquet ; il ne le compte jamais comme décodé.
    if (r == AVERROR(EAGAIN)) return KN_SEND_AGAIN;
    return r;
}

int kn_decoder_send(kn_decoder *d, const uint8_t *data, int len, int64_t pts) {
    return kn_decoder_send_parts(d, NULL, 0, data, len, pts);
}

// 1 : une image (la plus récente des images prêtes), 0 : rien, < 0 : erreur.
int kn_decoder_receive(kn_decoder *d, kn_frame *out) {
    int got = 0, bad = 0;
    for (;;) {
        int r = avcodec_receive_frame(d->ctx, d->frame);
        if (r == AVERROR(EAGAIN) || r == AVERROR_EOF) break;
        if (r < 0) return r;
        // Le décodeur HEVC du Pi qui refuse une image ne rend pas d'erreur : FFmpeg donne l'image marquée abîmée.
        // Elle compte comme une erreur, pour que le processeur prenne la suite s'il les refuse toutes.
        if (d->frame->format == AV_PIX_FMT_DRM_PRIME && (d->frame->flags & AV_FRAME_FLAG_CORRUPT)) {
            av_frame_unref(d->frame);
            bad = 1;
            continue;
        }
        // Garder la dernière : celle qu'on montrera. Une image matérielle reste sur la carte : seule la
        // dernière est recopiée en mémoire, après la boucle (les images remplacées ne coûtent plus de
        // transfert, LINAPP-32).
        if (!d->out) d->out = av_frame_alloc();
        av_frame_unref(d->out);
        av_frame_move_ref(d->out, d->frame);
        got = 1;
        d->frames++;
    }
    if (!got) return bad ? AVERROR_EXTERNAL : 0;
    if (d->out->format == AV_PIX_FMT_VAAPI || d->out->format == AV_PIX_FMT_DRM_PRIME) {
        AVFrame *hwf = d->out;
        av_frame_unref(d->sw);
        // NV12 en 4:2:0 (VA-API : le format des surfaces, P010 en 10 bits, VUYX, 444P…
        // en 4:4:4). Sur le Pi, les images SAND du décodeur deviennent du NV12 linéaire
        // ici, ou du 4:2:0 planaire 10 bits pour un flux 10 bits.
        enum AVPixelFormat swf = d->ctx->sw_pix_fmt == AV_PIX_FMT_YUV420P10LE ? AV_PIX_FMT_YUV420P10LE : AV_PIX_FMT_NV12;
        if (hwf->format == AV_PIX_FMT_VAAPI && hwf->hw_frames_ctx) swf = ((AVHWFramesContext *)hwf->hw_frames_ctx->data)->sw_format;
        d->sw->format = swf;
        int r = av_hwframe_transfer_data(d->sw, hwf, 0);
        if (r < 0 && hwf->format == AV_PIX_FMT_DRM_PRIME && swf == AV_PIX_FMT_NV12) {
            // Le FFmpeg du Pi préfère parfois le 4:2:0 planaire.
            av_frame_unref(d->sw);
            d->sw->format = AV_PIX_FMT_YUV420P;
            r = av_hwframe_transfer_data(d->sw, hwf, 0);
        }
        if (r < 0) { av_frame_unref(hwf); return r; }
        d->sw->pts = hwf->pts;
        // La couleur et les métadonnées HDR10 suivent l'image recopiée.
        av_frame_copy_props(d->sw, hwf);
        av_frame_unref(hwf);
        av_frame_move_ref(d->out, d->sw);
    }
    AVFrame *f = d->out;
    memset(out, 0, sizeof *out);
    out->width = f->width;
    out->height = f->height;
    switch (f->format) {
    case AV_PIX_FMT_NV12: out->format = KN_FMT_NV12; break;
    case AV_PIX_FMT_YUV420P:
    case AV_PIX_FMT_YUVJ420P: out->format = KN_FMT_I420; break;
    case AV_PIX_FMT_P010LE: out->format = KN_FMT_P010; break;
    case AV_PIX_FMT_YUV420P10LE: out->format = KN_FMT_I010; break;
    default: out->format = KN_FMT_NONE; break;
    }
    for (int i = 0; i < 3; i++) { out->data[i] = f->data[i]; out->linesize[i] = f->linesize[i]; }
    out->pts = f->pts;
    out->bt709 = f->colorspace != AVCOL_SPC_BT470BG && f->colorspace != AVCOL_SPC_SMPTE170M;
    out->full_range = f->color_range == AVCOL_RANGE_JPEG || f->format == AV_PIX_FMT_YUVJ420P || f->format == AV_PIX_FMT_YUVJ444P;
    out->pq = f->color_trc == AVCOL_TRC_SMPTE2084;
    out->bt2020 = f->color_primaries == AVCOL_PRI_BT2020 || f->colorspace == AVCOL_SPC_BT2020_NCL;
    const AVFrameSideData *sd = av_frame_get_side_data(f, AV_FRAME_DATA_MASTERING_DISPLAY_METADATA);
    if (sd) {
        const AVMasteringDisplayMetadata *m = (const AVMasteringDisplayMetadata *)sd->data;
        if (m->has_luminance) {
            out->mastering_min = (float)av_q2d(m->min_luminance);
            out->mastering_max = (float)av_q2d(m->max_luminance);
        }
    }
    sd = av_frame_get_side_data(f, AV_FRAME_DATA_CONTENT_LIGHT_LEVEL);
    if (sd) {
        const AVContentLightMetadata *c = (const AVContentLightMetadata *)sd->data;
        out->max_cll = (float)c->MaxCLL;
        out->max_fall = (float)c->MaxFALL;
    }
    if (out->format == KN_FMT_NONE && to_bgra(d, f, out->bt709, out->full_range) == 0) {
        out->format = KN_FMT_BGRA;
        memset(out->data, 0, sizeof out->data);
        memset(out->linesize, 0, sizeof out->linesize);
        out->data[0] = d->rgb;
        out->linesize[0] = f->width * 4;
    }
    if (out->format == KN_FMT_NONE) {
        static int warned = 0;
        if (!warned++) av_log(NULL, AV_LOG_ERROR, "kybernow : format d'image non montré : %s\n", av_get_pix_fmt_name(f->format));
    }
    return 1;
}

void kn_decoder_close(kn_decoder *d) {
    if (!d) return;
    av_packet_free(&d->pkt);
    av_frame_free(&d->frame);
    av_frame_free(&d->sw);
    av_frame_free(&d->out);
    free(d->rgb);
    avcodec_free_context(&d->ctx);
    av_buffer_unref(&d->hw);
    free(d);
}

// Le FFmpeg de cette compilation sait-il le HEVC du Pi (hwaccel V4L2 request) ?
int kn_v4l2_request_built(void) {
#ifdef KN_V4L2_REQUEST
    return 1;
#else
    return 0;
#endif
}

// Le décodeur H.264 V4L2 (M2M) est-il dans ce FFmpeg ?
int kn_v4l2_m2m_built(void) { return avcodec_find_decoder_by_name("h264_v4l2m2m") != NULL; }

// Le profil a un point d'entrée de décodage (VLD).
static int has_vld(VADisplay dpy, VAProfile p) {
    int n = vaMaxNumEntrypoints(dpy);
    if (n <= 0) return 0;
    VAEntrypoint eps[n];
    int got = 0;
    if (vaQueryConfigEntrypoints(dpy, p, eps, &got) != VA_STATUS_SUCCESS) return 0;
    for (int i = 0; i < got; i++) if (eps[i] == VAEntrypointVLD) return 1;
    return 0;
}

// Ce que décode VA-API (premier nœud de rendu qui s'initialise) : bit 0 H.264,
// bit 1 HEVC, bit 2 AV1 (8 et 10 bits : profil 0), bit 3 HEVC 4:4:4 (le HEVC Main 10
// n'a pas de bit : personne ne le lisait, LINAPP-47). `vendor` : le pilote (« Mesa Gallium
// driver … for AMD Custom GPU 0405 »). -1 : pas de VA-API (pas de nœud de
// rendu, pas de pilote).
int kn_vaapi_probe(char *vendor, int len) {
    for (int node = 128; node < 136; node++) {
        char path[32];
        snprintf(path, sizeof path, "/dev/dri/renderD%d", node);
        int fd = open(path, O_RDWR | O_CLOEXEC);
        if (fd < 0) continue;
        VADisplay dpy = vaGetDisplayDRM(fd);
        int major = 0, minor = 0;
        if (!dpy || vaInitialize(dpy, &major, &minor) != VA_STATUS_SUCCESS) { close(fd); continue; }
        const char *v = vaQueryVendorString(dpy);
        if (vendor && len > 0) snprintf(vendor, len, "%s", v ? v : "");
        int n = vaMaxNumProfiles(dpy);
        int mask = 0;
        if (n > 0) {
            VAProfile profiles[n];
            int got = 0;
            if (vaQueryConfigProfiles(dpy, profiles, &got) == VA_STATUS_SUCCESS) {
                for (int i = 0; i < got; i++) {
                    VAProfile p = profiles[i];
                    if (!has_vld(dpy, p)) continue;
                    if (p == VAProfileH264High || p == VAProfileH264Main || p == VAProfileH264ConstrainedBaseline) mask |= 1;
                    if (p == VAProfileHEVCMain) mask |= 2;
                    if (p == VAProfileAV1Profile0) mask |= 4;
                    if (p == VAProfileHEVCMain444) mask |= 8;
                }
            }
        }
        vaTerminate(dpy);
        close(fd);
        return mask;
    }
    return -1;
}
