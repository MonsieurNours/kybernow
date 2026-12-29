/*
 * Essai d'un VideoToolbox muet (Mac 0096, docs/kyber-changes.md) : à partir de
 * la sixième image, il ne répond plus, vidage compris, puis répond en retard,
 * l'encodeur déjà fermé. Ou il se tait seulement au vidage.
 *
 *   encoder-mute-test [hevc_videotoolbox|h264_videotoolbox]
 *
 * Vérifie, et échoue (1) sinon : une erreur en 3 s environ, une fermeture qui
 * n'attend pas VideoToolbox, un nouvel encodeur qui marche aussitôt, et des
 * réponses en retard sans effet (à lancer avec -fsanitize=address pour voir
 * une mémoire déjà libérée).
 *
 * Le même fichier fait la fausse couche (-DMUTE, une bibliothèque qui se place
 * entre FFmpeg et VideoToolbox) et l'essai. Pas livré. Sur le Mac, avec
 * R=<rootfs-arm64-macos> :
 *   cc -O1 -g -fsanitize=address -DMUTE -dynamiclib -o libmute.dylib encoder-mute-test.c \
 *      -install_name @rpath/libmute.dylib -framework VideoToolbox -framework CoreMedia \
 *      -framework CoreVideo -framework CoreFoundation
 *   cc -O1 -g -fsanitize=address -o encoder-mute-test encoder-mute-test.c -I$R/include \
 *      libmute.dylib -Wl,-rpath,. \
 *      $(PKG_CONFIG_PATH=$R/lib/pkgconfig pkg-config --static --libs libavcodec libavutil) -lc++
 */
#include <stdatomic.h>
#include <stdint.h>

/* De l'essai à la fausse couche. */
extern atomic_int mute_from;      /* muet à partir de cette image ; -1 : jamais */
extern atomic_int mute_flush;     /* muet au vidage seulement */
extern atomic_llong mute_until;   /* quand il répond de nouveau (µs, horloge du Mac) */
extern atomic_int mute_late;      /* réponses données en retard */

#ifdef MUTE

#include <VideoToolbox/VideoToolbox.h>
#include <time.h>
#include <unistd.h>

#define MUTE_FOR_US 8000000

atomic_int mute_from = -1, mute_flush, mute_late;
atomic_llong mute_until;
static atomic_int answered;
static VTCompressionOutputCallback answer;

static int64_t now_us(void) { return clock_gettime_nsec_np(CLOCK_UPTIME_RAW) / 1000; }

static void hold(void)
{
    long long none = 0;
    atomic_compare_exchange_strong(&mute_until, &none, now_us() + MUTE_FOR_US);
}

static void output(void *ctx, void *frame, OSStatus status, VTEncodeInfoFlags flags, CMSampleBufferRef buf)
{
    int from = atomic_load(&mute_from);
    if (from < 0 || atomic_fetch_add(&answered, 1) < from) {
        answer(ctx, frame, status, flags, buf);
        return;
    }
    hold();
    if (buf)
        CFRetain(buf);
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (atomic_load(&mute_until) - now_us()) * 1000),
                   dispatch_get_global_queue(QOS_CLASS_DEFAULT, 0), ^{
        answer(ctx, frame, status, flags, buf);
        if (buf)
            CFRelease(buf);
        atomic_fetch_add(&mute_late, 1);
    });
}

static OSStatus create(CFAllocatorRef a, int32_t w, int32_t h, CMVideoCodecType type, CFDictionaryRef spec,
                       CFDictionaryRef attrs, CFAllocatorRef data, VTCompressionOutputCallback cb, void *ctx,
                       VTCompressionSessionRef *out)
{
    answer = cb;
    return VTCompressionSessionCreate(a, w, h, type, spec, attrs, data, output, ctx, out);
}

static OSStatus complete(VTCompressionSessionRef session, CMTime until)
{
    if (atomic_load(&mute_flush))
        hold();
    while (now_us() < atomic_load(&mute_until) + (atomic_load(&mute_until) ? 200000 : 0))
        usleep(20000);
    return VTCompressionSessionCompleteFrames(session, until);
}

#define INTERPOSE(mine, theirs) \
    __attribute__((used, section("__DATA,__interpose"))) \
    static const struct { const void *a, *b; } interpose_##mine = { (const void *)mine, (const void *)theirs };
INTERPOSE(create, VTCompressionSessionCreate)
INTERPOSE(complete, VTCompressionSessionCompleteFrames)

#else

#include <libavcodec/avcodec.h>
#include <libavutil/opt.h>
#include <libavutil/time.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define W 1280
#define H 720

static int failed;

static void check(int ok, const char *what)
{
    printf("%s : %s\n", ok ? "bon   " : "ÉCHEC ", what);
    failed |= !ok;
}

static AVCodecContext *open_encoder(const char *name)
{
    const AVCodec *codec = avcodec_find_encoder_by_name(name);
    AVCodecContext *enc = avcodec_alloc_context3(codec);
    enc->width = W;
    enc->height = H;
    enc->pix_fmt = AV_PIX_FMT_NV12;
    enc->time_base = AV_TIME_BASE_Q;
    enc->framerate = (AVRational){ 60, 1 };
    enc->bit_rate = 10000000;
    enc->flags |= AV_CODEC_FLAG_GLOBAL_HEADER;
    av_opt_set(enc, "bf", "0", 0);
    av_opt_set(enc, "kn_vbv_frames", "1", 0);
    av_opt_set(enc->priv_data, "realtime", "1", 0);
    if (avcodec_open2(enc, codec, NULL) < 0) {
        fprintf(stderr, "%s ne s'ouvre pas\n", name);
        _exit(2);
    }
    return enc;
}

/* Donne `n` images, puis vide si demandé ; rend le nombre d'images sorties. */
static int encode(AVCodecContext *enc, int n, int flush, int *error)
{
    AVPacket *pkt = av_packet_alloc();
    int out = 0, ret = 0;
    for (int i = 0; i < n + flush && ret >= 0; i++) {
        AVFrame *f = NULL;
        if (i < n) {
            f = av_frame_alloc();
            f->format = enc->pix_fmt;
            f->width = W;
            f->height = H;
            f->color_range = AVCOL_RANGE_MPEG;
            av_frame_get_buffer(f, 0);
            memset(f->data[0], 40 + 3 * i, f->linesize[0] * H);
            memset(f->data[1], 128, f->linesize[1] * H / 2);
            f->pts = i * INT64_C(16667);
        }
        ret = avcodec_send_frame(enc, f);
        av_frame_free(&f);
        while (ret >= 0 && (ret = avcodec_receive_packet(enc, pkt)) >= 0) {
            out++;
            av_packet_unref(pkt);
        }
        if (ret == AVERROR(EAGAIN))
            ret = 0;
    }
    av_packet_free(&pkt);
    *error = ret;
    return out;
}

static void *watchdog(void *arg)
{
    sleep(40);
    puts("ÉCHEC : toujours bloqué après 40 s");
    fflush(stdout);
    _exit(1);
    return arg;
}

static void run(const char *name, int from, int flush)
{
    AVCodecContext *enc = open_encoder(name);
    int64_t start = av_gettime_relative(), stopped, closed;
    char line[200];
    int error, out;

    atomic_store(&mute_until, 0);
    atomic_store(&mute_late, 0);
    atomic_store(&mute_from, from);
    atomic_store(&mute_flush, flush);
    out = encode(enc, 12, flush, &error);
    stopped = av_gettime_relative();
    avcodec_free_context(&enc);
    closed = av_gettime_relative();
    snprintf(line, sizeof(line), "muet %s : %d images, arrêt après %.1f s, fermeture en %.1f s",
             flush ? "au vidage" : "en route", out, (stopped - start) / 1e6, (closed - stopped) / 1e6);
    check(error < 0 && stopped - start < 4500000 && closed - stopped < 1000000, line);

    /* L'ancienne session, toujours muette, ne gêne pas la nouvelle. */
    atomic_store(&mute_from, -1);
    atomic_store(&mute_flush, 0);
    atomic_store(&mute_until, 0);
    enc = open_encoder(name);
    out = encode(enc, 30, 0, &error);
    avcodec_free_context(&enc);
    snprintf(line, sizeof(line), "un nouvel encodeur aussitôt : %d images sur 30", out);
    check(out == 30, line);

    if (flush)
        return;
    for (int i = 0; i < 100 && !atomic_load(&mute_late); i++)
        usleep(100000);
    usleep(500000);
    snprintf(line, sizeof(line), "%d réponse en retard, après la fermeture, sans effet", atomic_load(&mute_late));
    check(atomic_load(&mute_late) == 1, line);
}

int main(int argc, char **argv)
{
    const char *name = argc > 1 ? argv[1] : "hevc_videotoolbox";
    pthread_t dog;

    setvbuf(stdout, NULL, _IOLBF, 0);
    av_log_set_level(AV_LOG_ERROR);
    pthread_create(&dog, NULL, watchdog, NULL);
    run(name, 5, 0);
    run(name, -1, 1);
    puts(failed ? "ÉCHEC" : "RÉUSSI");
    return failed;
}
#endif
