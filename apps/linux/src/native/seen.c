// La fenêtre est-elle encore à l'écran ? Sous Wayland, un bureau ne dit pas à une app qu'il l'a réduite, couverte en
// entier, ou que l'écran est éteint. Mais il ne répond plus à « préviens-moi à la prochaine image » (`wl_surface.frame`).
// On le lui demande de temps en temps, sur la surface de SDL, sans rien y changer. Fil principal, connexion de SDL, dans
// une file à nous, comme wayland_hdr.c.

#include <stdint.h>
#include <stdlib.h>
#include <time.h>

#include <wayland-client.h>
#include <SDL.h>
#include <SDL_syswm.h>

// D'une réponse à la question suivante.
#define EVERY_MS 1000
// Ce qu'un tour de boucle peut compter au plus : si l'app elle-même s'est figée, la réponse est peut-être là, pas encore lue.
#define TURN_MS 250

typedef struct {
    struct wl_display *dpy;
    struct wl_event_queue *queue;
    struct wl_surface *surface, *wrapper;
    struct wl_callback *cb;
    uint64_t heard, turned;
    uint32_t waited;
} kn_seen;

static uint64_t now_ms(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (uint64_t)t.tv_sec * 1000 + (uint64_t)t.tv_nsec / 1000000;
}

static void done(void *d, struct wl_callback *cb, uint32_t time) {
    (void)time;
    kn_seen *s = d;
    wl_callback_destroy(cb);
    s->cb = NULL;
    s->heard = now_ms();
}
static const struct wl_callback_listener listener = { done };

// NULL : pas une fenêtre Wayland.
kn_seen *kn_seen_open(SDL_Window *window) {
    SDL_SysWMinfo info;
    SDL_VERSION(&info.version);
    if (!SDL_GetWindowWMInfo(window, &info) || info.subsystem != SDL_SYSWM_WAYLAND || !info.info.wl.surface) return NULL;
    kn_seen *s = calloc(1, sizeof *s);
    if (!s) return NULL;
    s->dpy = info.info.wl.display;
    s->surface = info.info.wl.surface;
    s->queue = wl_display_create_queue(s->dpy);
    s->wrapper = wl_proxy_create_wrapper(s->surface);
    if (!s->queue || !s->wrapper) {
        if (s->wrapper) wl_proxy_wrapper_destroy(s->wrapper);
        if (s->queue) wl_event_queue_destroy(s->queue);
        free(s);
        return NULL;
    }
    wl_proxy_set_queue((struct wl_proxy *)s->wrapper, s->queue);
    return s;
}

// Depuis combien de temps le bureau ne répond plus, en ms, boucle en marche ; 0 : il répond.
uint32_t kn_seen_turn(kn_seen *s) {
    wl_display_dispatch_queue_pending(s->dpy, s->queue);
    uint64_t now = now_ms(), since = now - s->turned;
    s->turned = now;
    if (s->cb) return s->waited += (uint32_t)(since < TURN_MS ? since : TURN_MS);
    if (now - s->heard < EVERY_MS) return 0;
    s->cb = wl_surface_frame(s->wrapper);
    if (!s->cb) return 0;
    wl_callback_add_listener(s->cb, &listener, s);
    wl_surface_commit(s->surface);
    wl_display_flush(s->dpy);
    s->waited = 0;
    return 0;
}

void kn_seen_close(kn_seen *s) {
    if (s->cb) wl_callback_destroy(s->cb);
    wl_proxy_wrapper_destroy(s->wrapper);
    wl_event_queue_destroy(s->queue);
    free(s);
}
