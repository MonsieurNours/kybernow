// Manette virtuelle à vibreur (uinput) : stick à 125 Hz, bouton A toutes les 100 ms, chaque ordre de vibration
// accepté au bout de `lent` ms, comme une liaison Bluetooth chargée. vibreur <secondes> <lent ms>
#include <fcntl.h>
#include <linux/uinput.h>
#include <math.h>
#include <poll.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <time.h>
#include <unistd.h>
static int fd, slow; static volatile int stop; static int uploads, plays, stops;
static long long ms(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec * 1000LL + t.tv_nsec / 1000000; }
static void ev(int t, int c, int v) { struct input_event e = {0}; e.type = t; e.code = c; e.value = v; if (write(fd, &e, sizeof e) < 0) {} }
static void *moteurs(void *u __attribute__((unused))) {
    while (!stop) {
        struct pollfd p = {fd, POLLIN, 0}; if (poll(&p, 1, 50) <= 0) continue;
        struct input_event e; if (read(fd, &e, sizeof e) != sizeof e) continue;
        if (e.type == EV_UINPUT && e.code == UI_FF_UPLOAD) {
            struct uinput_ff_upload r = {0}; r.request_id = e.value; ioctl(fd, UI_BEGIN_FF_UPLOAD, &r);
            uploads++; usleep(slow * 1000); r.retval = 0; ioctl(fd, UI_END_FF_UPLOAD, &r);
        } else if (e.type == EV_UINPUT && e.code == UI_FF_ERASE) {
            struct uinput_ff_erase r = {0}; r.request_id = e.value; ioctl(fd, UI_BEGIN_FF_ERASE, &r); r.retval = 0; ioctl(fd, UI_END_FF_ERASE, &r);
        } else if (e.type == EV_FF) { if (e.value) plays++; else stops++; }
    }
    return 0;
}
int main(int n, char **a) {
    int secs = atoi(a[1]); slow = atoi(a[2]);
    fd = open("/dev/uinput", O_RDWR | O_NONBLOCK); if (fd < 0) { perror("uinput"); return 1; }
    ioctl(fd, UI_SET_EVBIT, EV_KEY); for (int b = BTN_A; b <= BTN_THUMBR; b++) ioctl(fd, UI_SET_KEYBIT, b);
    ioctl(fd, UI_SET_EVBIT, EV_ABS); ioctl(fd, UI_SET_EVBIT, EV_FF); ioctl(fd, UI_SET_FFBIT, FF_RUMBLE);
    struct uinput_user_dev d; memset(&d, 0, sizeof d); strcpy(d.name, "Manette a vibreur"); d.id.bustype = BUS_BLUETOOTH; d.id.vendor = 0x045e; d.id.product = 0x02fd; d.ff_effects_max = 16;
    int ax[] = {ABS_X, ABS_Y, ABS_Z, ABS_RZ};
    for (int i = 0; i < 4; i++) { ioctl(fd, UI_SET_ABSBIT, ax[i]); d.absmin[ax[i]] = -32768; d.absmax[ax[i]] = 32767; }
    if (write(fd, &d, sizeof d) != sizeof d || ioctl(fd, UI_DEV_CREATE)) { perror("create"); return 1; }
    pthread_t t; pthread_create(&t, 0, moteurs, 0); sleep(3);
    long long t0 = ms(); int down = 0;
    for (int i = 0; i < secs * 125; i++) {
        double w = i * 0.035; ev(EV_ABS, ABS_X, 30000 * cos(w)); ev(EV_ABS, ABS_Y, 30000 * sin(w));
        if (i % 12 == 0) { down = !down; ev(EV_KEY, BTN_A, down); }
        ev(EV_SYN, SYN_REPORT, 0);
        long long due = t0 + (i + 1) * 8, w2 = due - ms(); if (w2 > 0) usleep(w2 * 1000);
    }
    printf("ordres recus par la manette : %d, departs %d, arrets %d\n", uploads, plays, stops); stop = 1; pthread_join(t, 0); ioctl(fd, UI_DEV_DESTROY); return 0;
}
