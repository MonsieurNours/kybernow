#!/usr/bin/env python3
"""Scénario d'usage (UX scenario) de KyberNow Link pour la recette LG (Seller Lounge › Test Info).

PDF en anglais, avec les captures de brand/lg-store/screenshots. Le mot de passe du compte de
test n'y figure jamais : il se tape dans le champ « Test Account/Password » de Seller Lounge.

    pip install reportlab
    python3 brand/lg-store/ux-scenario.py      # écrit brand/lg-store/KyberNow-Link-UX-scenario.pdf
"""
import pathlib

from reportlab.lib.pagesizes import A4, landscape
from reportlab.lib.styles import getSampleStyleSheet
from reportlab.lib.units import mm
from reportlab.platypus import Image, PageBreak, Paragraph, SimpleDocTemplate, Spacer

here = pathlib.Path(__file__).resolve().parent
shots = here / "screenshots"
out = here / "KyberNow-Link-UX-scenario.pdf"

styles = getSampleStyleSheet()
h1, h2, body = styles["Title"], styles["Heading2"], styles["BodyText"]


def shot(name, caption):
    img = Image(str(shots / name), width=200 * mm, height=112.5 * mm)
    return [img, Paragraph(f"<i>{caption}</i>", body), Spacer(1, 4 * mm)]


def para(text):
    return Paragraph(text, body)


story = [
    Paragraph("KyberNow Link — UX scenario", h1),
    para("App ID: fr.leslignesclaires.kybernow · Version 1.12.2 · Native app, webOS 5 (2020) and later · "
         "Publisher: Les Lignes Claires (France) · Contact: hello@kybernow.app"),
    Spacer(1, 4 * mm),
    Paragraph("What the app does", h2),
    para("KyberNow Link shows the user's own computer on the TV, with low latency, to play PC games or use the "
         "desktop from the sofa. The computer runs our free host app, KyberNow Station (www.kybernow.app). "
         "The TV receives an encrypted HEVC/AV1 video stream and sends back the remote, keyboard, mouse and "
         "game controller input. No content is provided by the app itself: the TV shows the computer's screen."),
    Paragraph("Test environment", h2),
    para("Our demo PC <b>PC-DE-MATTHIEU</b> (Windows 11, KyberNow Station) stays on for the whole review and is "
         "reachable through our relay (share.kybernow.app), so no computer is needed on the tester's network. "
         "The test account (e-mail and password) is entered in the \"Test Account/Password\" field of this "
         "submission. It has no two-factor authentication."),
    Paragraph("Login function", h2),
    para("A KyberNow account is optional. On the TV, \"Connect an account\" shows a short code; the user opens "
         "share.kybernow.app/tv on a phone or computer, signs in and enters the code. The TV never asks for the "
         "password. There is no in-app purchase and no advertising."),
    PageBreak(),
    Paragraph("Scenario 1 — Home screen and sign-in", h2),
    para("1. Launch KyberNow Link. The home screen lists the computers (first launch: a three-screen welcome, "
         "then the home screen).<br/>"
         "2. Select \"Connect an account\" (top right) and press OK: a code appears.<br/>"
         "3. On a phone or computer, open share.kybernow.app/tv, sign in with the test account and enter the code.<br/>"
         "4. The TV shows the account's computers, including PC-DE-MATTHIEU."),
    *shot("1-accueil.png", "Home screen: computer, profiles (Game, Desktop, Max, Auto), Connect, settings."),
    PageBreak(),
    Paragraph("Scenario 2 — Session on the computer", h2),
    para("1. Select PC-DE-MATTHIEU and press OK (\"Connect\").<br/>"
         "2. The PC's desktop appears full screen. The Magic Remote moves the pointer; OK clicks.<br/>"
         "3. A Bluetooth game controller paired in the TV settings becomes a player on the PC.<br/>"
         "4. Press Back: the session menu opens (picture quality, controllers, shortcuts, disconnect).<br/>"
         "5. Select \"Disconnect\" to return to the home screen."),
    *shot("51-session-autre-reseau.png", "Session reached from another network through the relay."),
    PageBreak(),
    Paragraph("Scenario 3 — Picture settings and Auto test", h2),
    para("1. On the home screen, select \"Settings\" next to a computer.<br/>"
         "2. Picture: resolution, refresh rate, bitrate and HDR. \"Auto\" tests the network and proposes settings."),
    *shot("6c-reglages-image-auto.png", "Picture settings of a computer."),
    *shot("50b-profil-auto-reglages-proposes.png", "Auto profile: proposed settings after the network test."),
    PageBreak(),
    Paragraph("Scenario 4 — App settings and shortcuts", h2),
    para("App settings (top right): language (French/English), sound (Auto, Stereo, 5.1 Dolby to an AV receiver), "
         "controllers test, accounts (sign out), about (licence AGPL-3.0, send the log).<br/>"
         "The shortcuts list explains the remote and controller combinations during a session."),
    *shot("60-raccourcis.png", "Shortcuts list."),
    Paragraph("Remote keys", h2),
    para("Arrows and OK navigate everywhere. Back goes up one screen; in a session it opens the session menu; on "
         "the home screen it quits the app. The Magic Remote pointer works on every screen."),
]

SimpleDocTemplate(str(out), pagesize=landscape(A4), leftMargin=15 * mm, rightMargin=15 * mm,
                  topMargin=12 * mm, bottomMargin=12 * mm, title="KyberNow Link — UX scenario").build(story)
print(out.relative_to(here.parents[1]))
