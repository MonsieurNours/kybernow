/*
 * Essai de l'image immobile (Mac 0097, docs/kyber-changes.md) : le vrai fil
 * d'encodage de la Station (txproto, encode.c), nourri d'images fabriquées au
 * lieu d'une capture, avec les options de la Station Mac.
 *
 *   still-screen-test [h264_videotoolbox|hevc_videotoolbox]
 *
 * Vérifie, et échoue (1) sinon :
 *  1. une page qui apparaît puis ne bouge plus est encodée de nouveau, dix
 *     fois, et gagne en netteté ;
 *  2. plus rien ne sort après deux secondes ;
 *  3. une image neuve passe tout de suite, plus récente que tout ce qui est
 *     sorti, et remet le compte à zéro ;
 *  4. captée avant la dernière répétition mais arrivée après, elle garde un
 *     horodatage qui avance ;
 *  5. un changement de définition en pleine série repart d'une image clé, à la
 *     nouvelle taille, et l'affinage reprend ;
 *  6. une vidéo à 24 images par seconde n'est jamais répétée ;
 *  7. des images qui se suivent à leur rythme (une frappe) ne le sont pas non
 *     plus, et l'affinage reprend dès qu'il en manque une.
 *
 * Pas livré. Sur le Mac, après server/macos/scripts/build-kyber.sh, avec
 * K=<sources de Kyber>/kysdk/kymedia et R=<rootfs-arm64-macos> :
 *   cc -O2 -o still-screen-test still-screen-test.c -I$R/include \
 *      -I$K/subprojects/txproto/src/include \
 *      $K/builddir-macos/subprojects/txproto/src/libtxproto.0.dylib.p/*.o -L$R/lib \
 *      $(PKG_CONFIG_PATH=$R/lib/pkgconfig pkg-config --static --libs libavcodec \
 *        libavfilter libavformat libavdevice libswscale libswresample) -llua -lc++ \
 *      -framework AppKit -framework ScreenCaptureKit -framework AVFoundation \
 *      -framework QuartzCore -framework Metal -Wl,-rpath,$R/lib
 */
#include <libavutil/hwcontext.h>
#include <libavutil/time.h>
#include <libtxproto/encode.h>
#include <libtxproto/events.h>
#include <libtxproto/fifo_frame.h>
#include <libtxproto/fifo_packet.h>
#include <libtxproto/log.h>
#include <math.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define W 1920
#define H 1080
#define W2 1280
#define H2 720
#define MAX_PACKETS 4096

static uint8_t pages[3][W * H];
static AVFrame *images[3]; /* unie, lettres, lettres à une autre définition */
static EncodingContext *enc;
static struct { AVPacket *pkt; int64_t at; } out[MAX_PACKETS];
static int n_out, n_decoded, failed;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static AVCodecContext *dec;
static AVFrame *shown;

static unsigned rnd = 7;
static unsigned next_rnd(void) { rnd = rnd * 1103515245u + 12345u; return rnd >> 8; }

static void check(int ok, const char *what)
{
    printf("%s : %s\n", ok ? "bon   " : "ÉCHEC ", what);
    failed |= !ok;
}

/* Une page unie (0), une page de lettres (1). */
static void draw(uint8_t *page, int letters, int w, int h)
{
    memset(page, letters ? 235 : 90, w * h);
    for (int y = 8; letters && y + 14 < h; y += 20)
        for (int x = 40; x + 10 < w - 40; x += 12) {
            unsigned glyph = next_rnd() ^ next_rnd() << 12;
            for (int j = 0; j < 14; j++)
                for (int i = 0; i < 10; i++)
                    if (glyph >> (j / 2 * 4 + i / 3) & 1)
                        page[(y + j) * w + x + i] = 30;
        }
}

static AVFrame *surface(AVBufferRef *device, const uint8_t *page, int w, int h)
{
    AVFrame *in = av_frame_alloc(), *hw = av_frame_alloc();
    AVBufferRef *pool = av_hwframe_ctx_alloc(device);
    AVHWFramesContext *hwfc = (AVHWFramesContext *)pool->data;
    hwfc->format = AV_PIX_FMT_VIDEOTOOLBOX;
    hwfc->sw_format = in->format = AV_PIX_FMT_NV12;
    hwfc->width = in->width = w;
    hwfc->height = in->height = h;
    if (av_hwframe_ctx_init(pool) < 0 || av_frame_get_buffer(in, 0) < 0 || av_hwframe_get_buffer(pool, hw, 0) < 0)
        _exit(2);
    for (int y = 0; y < h; y++)
        memcpy(in->data[0] + y * in->linesize[0], page + y * w, w);
    for (int y = 0; y < h / 2; y++)
        memset(in->data[1] + y * in->linesize[1], 128, w);
    av_hwframe_transfer_data(hw, in, 0);
    av_frame_free(&in);
    av_buffer_unref(&pool);
    hw->width = w;
    hw->height = h;
    hw->color_range = AVCOL_RANGE_MPEG;
    hw->color_primaries = AVCOL_PRI_BT709;
    hw->color_trc = AVCOL_TRC_BT709;
    hw->colorspace = AVCOL_SPC_BT709;
    hw->opaque_ref = av_buffer_allocz(sizeof(FormatExtraData));
    FormatExtraData *fe = (FormatExtraData *)hw->opaque_ref->data;
    fe->time_base = AV_TIME_BASE_Q;
    fe->avg_frame_rate = (AVRational){ 60, 1 };
    return hw;
}

/* Comme une capture : l'horodatage est celui de l'image, captée `age` µs plus tôt. */
static int64_t give_late(int page, int64_t age)
{
    AVFrame *f = av_frame_clone(images[page]);
    int64_t pts = av_gettime_relative();
    f->pts = pts - age;
    sp_frame_fifo_push(enc->src_frames, f);
    av_frame_free(&f);
    return pts;
}

static int64_t give(int page) { return give_late(page, 0); }

static void *reader(void *arg)
{
    AVPacket *pkt;
    while ((pkt = sp_packet_fifo_pop(enc->dst_packets))) {
        pthread_mutex_lock(&lock);
        if (n_out < MAX_PACKETS) {
            out[n_out].pkt = pkt;
            out[n_out++].at = av_gettime_relative();
        }
        pthread_mutex_unlock(&lock);
    }
    return arg;
}

static int count(void)
{
    pthread_mutex_lock(&lock);
    int n = n_out;
    pthread_mutex_unlock(&lock);
    return n;
}

/* Netteté (dB) de ce que montre l'appareil après les `upto` premiers paquets. */
static double sharpness(int upto, const uint8_t *page, int w, int h)
{
    double e = 0;
    for (; n_decoded < upto; n_decoded++) {
        avcodec_send_packet(dec, out[n_decoded].pkt);
        avcodec_receive_frame(dec, shown);
    }
    if (shown->width != w || shown->height != h)
        return 0;
    for (int y = 0; y < h; y++)
        for (int x = 0; x < w; x++) {
            double d = shown->data[0][y * shown->linesize[0] + x] - page[y * w + x];
            e += d * d;
        }
    return 10 * log10(219.0 * 219 / fmax(e / (w * h), 1e-6));
}

int main(int argc, char **argv)
{
    const char *name = argc > 1 ? argv[1] : "hevc_videotoolbox";
    AVBufferRef *device = NULL, *ref = sp_encoder_alloc();
    AVDictionary *init = NULL;
    atomic_int_fast64_t epoch = 0;
    pthread_t thread;
    char line[200];

    sp_log_init(SP_LOG_ERROR);
    av_log_set_level(AV_LOG_ERROR);
    if (av_hwdevice_ctx_create(&device, AV_HWDEVICE_TYPE_VIDEOTOOLBOX, NULL, NULL, 0) < 0)
        return 2;
    for (int i = 0; i < 3; i++) {
        int w = i == 2 ? W2 : W, h = i == 2 ? H2 : H;
        draw(pages[i], i, w, h);
        images[i] = surface(device, pages[i], w, h);
    }

    enc = (EncodingContext *)ref->data;
    enc->codec = avcodec_find_encoder_by_name(name);
    if (!enc->codec || sp_encoder_init(ref, NULL) < 0)
        return 2;
    /* kyavservice, txproto/video.rs et rate_control.rs. */
    av_dict_parse_string(&enc->codec_config, "flags=+global_header:prio_speed=1:realtime=1:"
                         "power_efficient=0:bf=0:kn_vbv_frames=1:g=600:b=10000000", "=", ":", 0);
    av_dict_set(&init, "fifo_size", "1", 0);
    sp_encoder_ctrl(ref, SP_EVENT_CTRL_OPTS | SP_EVENT_FLAG_IMMEDIATE, init);
    sp_packet_fifo_set_block_flags(enc->dst_packets, PACKET_FIFO_BLOCK_NO_INPUT);
    sp_packet_fifo_set_max_queued(enc->dst_packets, -1);
    give(0);
    if (sp_encoder_ctrl(ref, SP_EVENT_CTRL_START, (void *)&epoch) < 0 ||
        sp_encoder_ctrl(ref, SP_EVENT_CTRL_COMMIT, NULL) < 0)
        return 2;
    dec = avcodec_alloc_context3(avcodec_find_decoder(enc->codec->id));
    dec->flags |= AV_CODEC_FLAG_LOW_DELAY;
    dec->thread_count = 1;
    dec->extradata = av_mallocz(enc->avctx->extradata_size + AV_INPUT_BUFFER_PADDING_SIZE);
    memcpy(dec->extradata, enc->avctx->extradata, enc->avctx->extradata_size);
    dec->extradata_size = enc->avctx->extradata_size;
    shown = av_frame_alloc();
    if (avcodec_open2(dec, NULL, NULL) < 0)
        return 2;
    pthread_create(&thread, NULL, reader, NULL);
    usleep(4000000);

    /* 1 et 2. */
    int before = count();
    int64_t asked = give(1);
    usleep(60000);
    double first = sharpness(count(), pages[1], W, H);
    usleep(1940000);
    int in_two = count() - before;
    double after = sharpness(count(), pages[1], W, H);
    usleep(1700000);
    int in_all = count() - before;
    snprintf(line, sizeof(line), "%d images en 2 s, netteté de %.1f à %.1f dB", in_two, first, after);
    check(in_two >= 9 && in_two <= 11 && after > first + 1, line);
    usleep(3000000);
    snprintf(line, sizeof(line), "%d images en tout, la dernière après %.1f s, puis %d", in_all,
             (out[before + in_all - 1].at - asked) / 1e6, count() - before - in_all);
    check(in_all == 11 && count() - before == in_all, line);

    /* 3 : au milieu d'une série de répétitions. */
    give(0);
    usleep(1020000);
    before = count();
    int64_t newest = out[before - 1].pkt->pts;
    asked = give(1);
    usleep(60000);
    int64_t took = count() > before ? out[before].at - asked : -1;
    int64_t pts = count() > before ? out[before].pkt->pts : 0;
    snprintf(line, sizeof(line), "image neuve en %.1f ms, plus récente que la précédente de %.0f ms",
             took / 1000.0, (pts - newest) / 1000.0);
    check(took >= 0 && took < 50000 && pts > newest, line);
    usleep(3600000);
    snprintf(line, sizeof(line), "compte remis à zéro : %d images depuis", count() - before);
    check(count() - before == 11, line);

    /* 4 : la répétition a au plus 200 ms, l'image en a 300. */
    give(0);
    usleep(1020000);
    before = count();
    newest = out[before - 1].pkt->pts;
    give_late(1, 300000);
    usleep(60000);
    pts = count() > before ? out[before].pkt->pts : 0;
    snprintf(line, sizeof(line), "image captée 300 ms plus tôt : horodatage plus récent de %lld µs",
             (long long)(pts - newest));
    check(pts > newest, line);
    int ordered = 1;
    usleep(500000);
    for (int i = 1; i < count(); i++)
        ordered &= out[i].pkt->pts > out[i - 1].pkt->pts;
    check(ordered, "aucun horodatage ne recule, du début à la fin");

    /* 5. */
    before = count();
    give(2);
    usleep(300000);
    int key = count() > before && out[before].pkt->flags & AV_PKT_FLAG_KEY;
    first = sharpness(count(), pages[2], W2, H2);
    usleep(3300000);
    after = sharpness(count(), pages[2], W2, H2);
    snprintf(line, sizeof(line), "%d x %d : %s, netteté de %.1f à %.1f dB, %d images", W2, H2,
             key ? "image clé" : "pas d'image clé", first, after, count() - before);
    check(key && first > 0 && after >= first && count() - before == 11, line);

    /* 6. */
    before = count();
    int64_t t = av_gettime_relative();
    for (int i = 0; i < 48; i++, t += 1000000 / 24) {
        int64_t wait = t - av_gettime_relative();
        if (wait > 0)
            usleep((useconds_t)wait);
        give(i & 1);
    }
    usleep(20000);
    snprintf(line, sizeof(line), "48 images données à 24 par seconde, %d sorties", count() - before);
    check(count() - before <= 48, line);

    /* 7 : une lettre toutes les 160 à 200 ms. */
    usleep(1000000);
    give(0);
    usleep(180000);
    give(1);
    before = count();
    for (int i = 0; i < 12; i++) {
        usleep(160000 + next_rnd() % 40000);
        give(i & 1);
    }
    usleep(100000);
    int typed = count() - before;
    usleep(2300000);
    snprintf(line, sizeof(line), "12 images à la vitesse d'une frappe, %d sorties, puis %d de plus", typed, count() - before - typed);
    check(typed <= 13 && count() - before - typed == 10, line);

    puts(failed ? "ÉCHEC" : "RÉUSSI");
    fflush(stdout);
    _exit(failed);
}
