#!/bin/bash
# Rend toutes les images du bloc dans rendus/ (environ dix minutes sur un M4 Max)
cd "$(dirname "$0")" || exit 1
B=/Applications/Blender.app/Contents/MacOS/Blender; O=rendus; mkdir -p "$O"
r(){ $B -b -P bloc.py -- --graine 7 "$@" 2>&1 | grep -iE "^Error|Traceback|Error:" ; }
A="--fond aucun --taille 1200 1200 --cadre 5.4 --ech 96"
for t in spectre glacier; do
  for c in g d; do r $A --teinte $t --seul $c --sortie $O/$t-$c.png; done
  r $A --teinte $t --seul d --allume 0 --sortie $O/$t-d-eteint.png
  r --fond aucun --taille 720 720 --cadre 5.6 --ech 48 --teinte $t --tour 25 --sortie $O/tour-$t
  # les quatre marques : Station (haut gauche), Link (bas droite), Share (les deux), Admin (aucune)
  r $A --teinte $t --gauche cristal --droite platre --sortie $O/marque-gauche-$t.png
  r $A --teinte $t --sortie $O/marque-droite-$t.png
  r $A --teinte $t --gauche cristal --droite cristal --sortie $O/marque-deux-$t.png
  r $A --teinte $t --gauche platre --droite platre --sortie $O/marque-aucune-$t.png
done
r $A --seul g --allume 0 --sortie $O/platre-eteint.png
r --taille 1920 1080 --ech 160 --sortie $O/scene-ferme.png
r --taille 1920 1080 --ech 160 --ouvert .75 --sortie $O/scene-ouvert.png
r --taille 1920 1080 --ech 160 --ouvert .35 --angle 28 --teinte glacier --sortie $O/scene-glacier.png
echo fini
