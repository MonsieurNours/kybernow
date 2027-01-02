// Ce que NearCore.swift appelle du cœur ; la fausse Station de stubs.swift y répond.
#include <stdbool.h>
#include <stdint.h>
struct KnConsole;
struct KnNearWatch;
typedef void (*KnNearCb)(void *userdata, const char *computer, const char *news_json);
char *kn_near(const struct KnConsole *c, const char *call_json);
struct KnNearWatch *kn_near_watch_start(const char *const *ids, const struct KnConsole *const *consoles, uintptr_t count, const char *hello_json, KnNearCb cb, void *userdata, void (*release)(void *userdata));
void kn_near_watch_present(const struct KnNearWatch *w, const char *hello_json);
void kn_near_watch_look(const struct KnNearWatch *w, bool on);
void kn_near_watch_computers(const struct KnNearWatch *w, const char *const *ids, const struct KnConsole *const *consoles, uintptr_t count);
void kn_near_watch_shows_watchers(const struct KnNearWatch *w);
void kn_near_watch_free(struct KnNearWatch *w);
