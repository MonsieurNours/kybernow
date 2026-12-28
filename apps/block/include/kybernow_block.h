/* Le bloc de cristal et la plongée (docs/plongee.md) : l'état commun à toutes
 * les plateformes, kybernow_rules::block. Écrit à la main ; un essai de
 * apps/block/src/capi.rs le compare au code. Longueurs en points, temps en
 * millisecondes. Un objet appartient à un seul fil. */
#ifndef KYBERNOW_BLOCK_H
#define KYBERNOW_BLOCK_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct KnBlock KnBlock;
/* Centre et côté du bloc ; hauteur, pour une stèle. */
typedef struct { double x, y, side; } KnBlockPlace;
typedef struct { double x, y, width, height; } KnBlockRect;
/* Une image à dessiner. */
typedef struct {
    float n[32];            /* l'entrée N du programme */
    uint32_t width, height; /* taille du rendu, en pixels */
    float fade;             /* opacité de l'instantané, par-dessus */
    float cover;            /* opacité de la surface, devant la vidéo */
    uint8_t program;        /* 0 vivant, 1 en images, 2 fixe : rien à dessiner par la carte */
    uint8_t phase;          /* 0 repos, 1 trait, 2 attente, 3 ouverture, 4 dedans, 5 passage à la vidéo, 6 parti, 7 fermeture, 8 trait qui s'éteint */
    bool capture;           /* garder d'abord l'image précédente */
    bool moving;            /* redemander une image */
} KnBlockFrame;

/* shape : 0 bloc, 1 stèle ; tint : 0 Spectre, 1 Glacier, 2 Rubis. */
KnBlock *kn_block_new(uint8_t shape, uint8_t tint, bool dark, KnBlockPlace place);
void kn_block_free(KnBlock *b);
void kn_block_set_surface(KnBlock *b, double width, double height, double scale);
void kn_block_set_reduced(KnBlock *b, bool on);
void kn_block_set_dark(KnBlock *b, bool dark);
void kn_block_set_look(KnBlock *b, uint8_t shape, uint8_t tint);
void kn_block_set_veil(KnBlock *b, double veil);
void kn_block_set_fixed(KnBlock *b, bool on);
void kn_block_set_pictures(KnBlock *b, bool on);
/* Rien ne peut être dessiné : les phases avancent quand même, l'app pose des images fixes. */
void kn_block_set_still(KnBlock *b, bool on);
/* Où la session montre la vidéo ; largeur nulle : l'image remplit la surface. */
void kn_block_set_stage(KnBlock *b, KnBlockRect area);
/* Taille de l'image de l'ordinateur ; largeur nulle : aucune. */
void kn_block_set_picture(KnBlock *b, double width, double height);
void kn_block_set_place(KnBlock *b, KnBlockPlace place);
void kn_block_move_to(KnBlock *b, KnBlockPlace place, double ms);
void kn_block_set_alive(KnBlock *b, bool on);
/* À demi éteint : de 0, éteint, à 1, en ligne. */
void kn_block_set_life(KnBlock *b, double life, double ms);
void kn_block_set_part(KnBlock *b, double part, double ms);
/* Faux, pour les trois : rien ne change, inutile de redessiner. */
bool kn_block_pointer(KnBlock *b, double x, double y);
bool kn_block_pointer_left(KnBlock *b);
bool kn_block_lean(KnBlock *b, double x, double y, bool now);
void kn_block_beam(KnBlock *b, double share, double ms);
void kn_block_open(KnBlock *b);
/* Avant, pendant ou après l'ouverture : retenu jusqu'à kn_block_close. */
void kn_block_video_ready(KnBlock *b);
void kn_block_close(KnBlock *b);
void kn_block_close_to(KnBlock *b, KnBlockPlace place);
/* Fige le trait et l'ouverture : essais, vitrine. */
void kn_block_pose(KnBlock *b, double beam, double opening);
/* kind : 0 normal, 1 première ouverture, 2 depuis un titre. */
void kn_block_startup(KnBlock *b, uint8_t kind, KnBlockPlace from, KnBlockPlace to);
/* Bit 0 : le programme vivant servira ; bit 1 : les images. À charger avant la première image. */
uint8_t kn_block_wants(KnBlock *b);
/* Niveau fixe : l'opacité de l'image de l'ordinateur sur le bloc fermé. */
float kn_block_still_picture(const KnBlockFrame *f);
/* Durée d'un rendu sur la carte graphique, jamais l'écart entre deux images. */
bool kn_block_rendered(KnBlock *b, double ms);
uint8_t kn_block_phase(KnBlock *b);
KnBlockPlace kn_block_place(KnBlock *b);
bool kn_block_tick(KnBlock *b, double now, KnBlockFrame *out);
void kn_block_home_at(bool first, double ms, double *opacity, double *shift);

#ifdef __cplusplus
}
#endif
#endif
