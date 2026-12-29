/*
 * Essai des images sautées par l'encodeur (Mac 0096, docs/kyber-changes.md) :
 * une page dense défile à 60 images par seconde, au rythme réel, avec les
 * options de la Station Mac. Chaque image est décodée et comparée à l'originale.
 *
 *   encoder-drop-test <h264_videotoolbox|hevc_videotoolbox> [largeur hauteur Mbit/s secondes]
 *   (3840 2160 10 30 par défaut)
 *
 * Échoue (1) si l'encodeur se tait 8 s (figé), si le décodeur refuse un paquet,
 * ou si la netteté s'effondre après un saut (les images suivantes
 * dépendaient de l'image sautée) ; 2 si rien n'a été sauté. Sur un Mac au
 * repos : trop chargé, il perd le rythme et saute peu. Contre le FFmpeg de
 * kyavserver, comme encoder-frame-bench.c. Pas livré. Sur le Mac :
 *   cc -O2 -o encoder-drop-test encoder-drop-test.c -I<rootfs>/include \
 *      $(PKG_CONFIG_PATH=<rootfs>/lib/pkgconfig pkg-config --static --libs libavcodec libavutil) -lc++
 */
#include <libavcodec/avcodec.h>
#include <libavutil/opt.h>
#include <libavutil/time.h>
#include <math.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define FPS 60
#define STEP 26 /* lignes de défilement par image */
#define MARGIN 4 /* dB */
#define SPAN 60 /* images avant de repartir dans l'autre sens */

static int w = 3840, h = 2160;
static uint8_t *page_y, *page_c; /* la page entière : h + STEP * SPAN lignes */
static atomic_llong beat;

static unsigned rnd = 7;
static unsigned next_rnd(void) { rnd = rnd * 1103515245u + 12345u; return rnd >> 8; }

/* Des lignes d'un alphabet de 40 lettres (5 × 7 points au hasard, agrandies, bords
 * adoucis), quelques-unes en couleur, de longueur inégale. */
static void draw_page(int lines)
{
    const int dot = w >= 2560 ? 3 : 2;
    uint64_t alphabet[40];
    for (int i = 0; i < 40; i++)
        alphabet[i] = ((uint64_t)next_rnd() << 20) ^ next_rnd();
    memset(page_y, 235, (size_t)w * lines);
    memset(page_c, 128, (size_t)w * lines / 2);
    for (int y = 8; y + 9 * dot < lines; y += 12 * dot) {
        int end = w * (30 + next_rnd() % 30) / 100;
        for (int x = 40; x + 6 * dot < end; x += 6 * dot) {
            unsigned r = next_rnd();
            int color = r % 9 == 0;
            uint64_t glyph = alphabet[next_rnd() % 40];
            if (r % 6 == 1)
                continue; /* une espace */
            for (int j = 0; j < 7 * dot; j++)
                for (int i = 0; i < 5 * dot; i++) {
                    if (!(glyph >> (j / dot * 5 + i / dot) & 1))
                        continue;
                    page_y[(size_t)(y + j) * w + x + i] = i % dot == 1 ? 40 : 110;
                    if (color) {
                        uint8_t *c = page_c + (size_t)((y + j) / 2) * w + ((x + i) & ~1);
                        c[0] = 90; c[1] = 200;
                    }
                }
        }
    }
}

static int top_line(int64_t n)
{
    int i = n % (2 * SPAN);
    return STEP * (i < SPAN ? i : 2 * SPAN - i);
}

static double psnr(const AVFrame *f, int top)
{
    double e = 0;
    long n = 0;
    for (int y = 0; y < h; y += 5)
        for (int x = 0; x < w; x += 3, n++) {
            double d = f->data[0][y * f->linesize[0] + x] - page_y[(size_t)(top + y) * w + x];
            e += d * d;
        }
    return 10 * log10(219.0 * 219 / fmax(e / n, 1e-6));
}

static void *watchdog(void *arg)
{
    for (;;) {
        usleep(200000);
        int64_t at = atomic_load(&beat);
        if (at && av_gettime_relative() - at > 8000000) {
            printf("ÉCHEC : figé, plus rien ne sort de l'encodeur depuis 8 s\n");
            fflush(stdout);
            _exit(1);
        }
    }
    return arg;
}

int main(int argc, char **argv)
{
    const char *name = argc > 1 ? argv[1] : "hevc_videotoolbox";
    double mbps = argc > 4 ? atof(argv[4]) : 10;
    int seconds = argc > 5 ? atoi(argv[5]) : 30;
    AVDictionary *o = NULL;
    int64_t start, dropped = 0, keys = 0, bytes = 0, out = 0; int64_t refused = 0;
    double worst = 99, sum[2] = { 0 }; /* avant le premier saut, après */
    int64_t count[2] = { 0 };
    pthread_t dog;

    if (argc > 3) {
        w = atoi(argv[2]) & ~1;
        h = atoi(argv[3]) & ~1;
    }
    setvbuf(stdout, NULL, _IOLBF, 0);
    av_log_set_level(AV_LOG_ERROR);
    page_y = malloc((size_t)w * (h + STEP * SPAN));
    page_c = malloc((size_t)w * (h + STEP * SPAN) / 2);
    draw_page(h + STEP * SPAN);

    const AVCodec *codec = avcodec_find_encoder_by_name(name);
    if (!codec) {
        fprintf(stderr, "encodeur %s absent de ce FFmpeg\n", name);
        return 2;
    }
    AVCodecContext *enc = avcodec_alloc_context3(codec);
    enc->width = w;
    enc->height = h;
    enc->pix_fmt = AV_PIX_FMT_NV12;
    enc->time_base = AV_TIME_BASE_Q;
    enc->framerate = (AVRational){ FPS, 1 };
    enc->color_range = AVCOL_RANGE_MPEG;
    enc->color_primaries = AVCOL_PRI_BT709;
    enc->color_trc = AVCOL_TRC_BT709;
    enc->colorspace = AVCOL_SPC_BT709;
    /* kyavservice, txproto/video.rs et rate_control.rs. */
    av_dict_set(&o, "flags", "+global_header", 0);
    av_dict_set(&o, "prio_speed", "1", 0);
    av_dict_set(&o, "realtime", "1", 0);
    av_dict_set(&o, "power_efficient", "0", 0);
    av_dict_set(&o, "bf", "0", 0);
    av_dict_set(&o, "kn_vbv_frames", "1", 0);
    av_dict_set(&o, "g", "600", 0);
    av_dict_set_int(&o, "b", (int64_t)(mbps * 1e6), 0);
    if (codec->id == AV_CODEC_ID_HEVC)
        av_dict_set(&o, "ref_recovery", "1", 0);
    if (avcodec_open2(enc, codec, &o) < 0) {
        fprintf(stderr, "%s ne s'ouvre pas\n", name);
        return 2;
    }

    AVCodecContext *dec = avcodec_alloc_context3(avcodec_find_decoder(codec->id));
    dec->flags |= AV_CODEC_FLAG_LOW_DELAY;
    dec->thread_type = FF_THREAD_SLICE;
    dec->extradata = av_mallocz(enc->extradata_size + AV_INPUT_BUFFER_PADDING_SIZE);
    memcpy(dec->extradata, enc->extradata, enc->extradata_size);
    dec->extradata_size = enc->extradata_size;
    if (avcodec_open2(dec, NULL, NULL) < 0)
        return 2;

    AVFrame *in = av_frame_alloc(), *shown = av_frame_alloc();
    AVPacket *pkt = av_packet_alloc();
    in->format = enc->pix_fmt;
    in->width = w;
    in->height = h;
    in->color_range = enc->color_range;

    pthread_create(&dog, NULL, watchdog, NULL);
    start = av_gettime_relative();
    for (int64_t n = 0; n < (int64_t)seconds * FPS; n++) {
        int top = top_line(n), got = 0, ret;
        int64_t wait = start + n * 1000000 / FPS - av_gettime_relative();
        if (wait > 0)
            usleep((useconds_t)wait);
        av_frame_unref(in);
        in->format = enc->pix_fmt;
        in->width = w;
        in->height = h;
        in->color_range = enc->color_range;
        if (av_frame_get_buffer(in, 0) < 0)
            return 2;
        for (int y = 0; y < h; y++)
            memcpy(in->data[0] + y * in->linesize[0], page_y + (size_t)(top + y) * w, w);
        for (int y = 0; y < h / 2; y++)
            memcpy(in->data[1] + y * in->linesize[1], page_c + (size_t)(top / 2 + y) * w, w);
        in->pts = n * 1000000 / FPS;

        atomic_store(&beat, av_gettime_relative());
        if (avcodec_send_frame(enc, in) < 0) {
            printf("ÉCHEC : image %lld refusée par l'encodeur\n", (long long)n);
            return 1;
        }
        while ((ret = avcodec_receive_packet(enc, pkt)) >= 0) {
            got = 1;
            out++;
            bytes += pkt->size;
            keys += !!(pkt->flags & AV_PKT_FLAG_KEY);
            if (avcodec_send_packet(dec, pkt) < 0)
                refused++;
            while (avcodec_receive_frame(dec, shown) >= 0) {
                double q = psnr(shown, top);
                if (dropped)
                    worst = fmin(worst, q);
                sum[dropped > 0] += q;
                count[dropped > 0]++;
            }
            av_packet_unref(pkt);
        }
        atomic_store(&beat, 0);
        if (ret != AVERROR(EAGAIN)) {
            printf("ÉCHEC : %s\n", av_err2str(ret));
            return 1;
        }
        dropped += !got;
    }
    printf("%s %dx%d à %g Mbit/s, %d s : %lld images sorties, %lld sautées, %lld clés, "
           "%.1f Mbit/s, netteté %.1f dB avant le premier saut, %.1f après (%.1f au pire), "
           "%lld paquets refusés\n",
           name, w, h, mbps, seconds, (long long)out, (long long)dropped, (long long)keys,
           bytes * 8 / 1e6 / seconds, sum[0] / count[0],
           count[1] ? sum[1] / count[1] : NAN, worst, (long long)refused);
    if (!count[1]) {
        puts("Aucune image sautée : rien d'essayé, baisser le débit");
        return 2;
    }
    /* Une image construite sur une autre que celle de l'encodeur perd 6 dB et
     * plus, et la suite avec elle jusqu'à l'image clé suivante. */
    if (refused || worst < sum[0] / count[0] - MARGIN) {
        puts("ÉCHEC : l'image ne revient pas après un saut");
        return 1;
    }
    puts("RÉUSSI");
    return 0;
}
