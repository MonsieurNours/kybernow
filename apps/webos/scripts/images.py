#!/usr/bin/env python3
"""Images de l'app webOS, copiées de la charte (brand/v3/produits) :

  - webos/icon.png (80 × 80) et webos/icon-large.png (130 × 130) : icônes du lanceur de webOS ;
  - brand/lg-store/icon-400.png (400 × 400) : l'icône du LG Content Store (Seller Lounge › Images), sur l'encre unie,
    sans lueur ni filigrane, que la recette de LG refuse (« Gradation effects » interdits) ;
  - assets/logo.png : le logo de KyberNow Link, haut de 48 px, des pages qui gardent l'ancien dessin.

webos/splash.png, l'écran de lancement, vient de l'app elle-même, qui le reprend sans que rien ne bouge :
    cargo run -p kybernow-ui --example demarrage -- apps/webos/webos/splash.png (dans apps/)

    python3 apps/webos/scripts/images.py
"""
import pathlib
import shutil

root = pathlib.Path(__file__).resolve().parents[3]
brand = root / "brand/v3/produits"
for source, to in {
    "icones-app/webos/icon.png": "apps/webos/webos/icon.png",
    "icones-app/webos/icon-large.png": "apps/webos/webos/icon-large.png",
    "icones-app/webos/store-400.png": "brand/lg-store/icon-400.png",
    "logos-png/link-spectre-dark-48.png": "apps/webos/assets/logo.png",
}.items():
    shutil.copyfile(brand / source, root / to)
    print(to)
