/* Le bloc de cristal, la plongée et les étapes d'une connexion (docs/plongee.md) :
 * l'état commun à toutes les plateformes, kybernow_rules::block et ::steps. Écrit à la main ; un essai de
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
    float n[36];            /* l'entrée N du programme */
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
/* L'étape n sur of d'une connexion est en cours, à partir de 1 : trait par parts, et lueur
 * qui passe, jusqu'à kn_block_open ou kn_block_close. */
void kn_block_step(KnBlock *b, uint32_t n, uint32_t of);
/* Le trait seul, à vitesse égale. */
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
/* Un écran en plus : le bloc à cheval sur le bord par où l'image entre. S'y rendre en KN_BLOCK_EDGE_MOVE ms. */
#define KN_BLOCK_EDGE_MOVE 360.0
KnBlockPlace kn_block_edge_place(bool right, double width, double height);

/* Les étapes d'une connexion : ce que montre l'écran. Tout va de 0 à 1. */
typedef struct KnSteps KnSteps;
typedef struct {
    float now, done;                      /* couleur du texte : à venir, en cours, faite */
    float plaster_accent, plaster_fill;   /* moitié de plâtre : du texte à l'accent, opacité du remplissage */
    float crystal_accent, crystal_fill;
    float line;                           /* la coupe, à l'accent */
    float light, from, to;                /* la lumière : opacité, morceau éclairé de la coupe */
    float note_alpha;                     /* la phrase ; sa place reste réservée */
    uint8_t state;                        /* 0 à venir, 1 en cours, 2 faite */
    uint8_t label, note;                  /* kn_steps_label_key(label), kn_steps_note_key(note) */
} KnStepRow;
typedef struct {
    double next;                          /* ms avant de rappeler kn_steps_tick : 0, à la prochaine image ; infini, jamais */
    KnStepRow rows[3];
    uint8_t count, current;               /* current part de 0 : kn_block_step(b, current + 1, count) */
    bool restarting;
} KnStepsView;
/* route : 0 ordinateur, 1 console allumée, 2 console en veille. */
KnSteps *kn_steps_new(uint8_t route, bool reduced);
void kn_steps_free(KnSteps *s);
void kn_steps_set_reduced(KnSteps *s, bool on);
/* stage : 0 préparation, 1 connexion, 2 premières images, 3 la Station redémarre. */
void kn_steps_at(KnSteps *s, uint8_t stage);
/* L'image est là : elle n'attend pas l'affichage. */
void kn_steps_picture(KnSteps *s);
/* now : la même horloge que kn_block_tick. */
bool kn_steps_tick(KnSteps *s, double now, KnStepsView *out);
/* Clés de apps/core/src/i18n/ecrans, « domaine:chemin » ; à ne pas libérer. */
const char *kn_steps_label_key(uint8_t label);
const char *kn_steps_note_key(uint8_t note);
const char *kn_steps_spoken_key(void);

#ifdef __cplusplus
}
#endif
#endif
