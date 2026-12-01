// Ce que StreamView.swift prend à kynput, pour l'essai : l'image remplit la vue.
#pragma once
#include <stdbool.h>
#include <stddef.h>
typedef struct { double x, y; } kynput_Position;
typedef struct { double width, height; } kynput_RectSize;
typedef struct kynput_VideoLayout kynput_VideoLayout;
static inline kynput_VideoLayout *kynput_video_layout_new(const kynput_RectSize *window, const kynput_RectSize *host) { return (kynput_VideoLayout *)window; }
static inline void kynput_video_layout_unref(kynput_VideoLayout *layout) {}
static inline void kynput_video_layout_set_window_size(kynput_VideoLayout *layout, const kynput_RectSize *size) {}
static inline void kynput_video_layout_set_host_size(kynput_VideoLayout *layout, const kynput_RectSize *size) {}
static inline bool kynput_video_layout_local_to_host(kynput_VideoLayout *layout, const kynput_Position *local, bool clamp, kynput_Position *host) { *host = *local; return true; }
static inline bool kynput_video_layout_host_to_local(kynput_VideoLayout *layout, const kynput_Position *host, kynput_Position *local) { *local = *host; return true; }
