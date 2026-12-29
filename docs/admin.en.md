# KyberNow Admin: the pages of version 0.90

English · [Français](admin.md)

Admin is the Station's settings page, in the browser. Its screens follow the mock-ups in `docs/refonte-0.90/cristal` (`admin.js`, `portail.js`). Everyday settings (displays, sound, lending) can also be changed in KyberNow Link, from a trusted device ([droits.en.md](droits.en.md)): Admin keeps them all, because it works without any device.

## Where each setting went

| Before 0.90 | Now | Address |
|---|---|---|
| Overview | Home: status, access request, current session, who has access, path, security, events | `#/` |
| Link devices: list, role, app at start, sessions, forget | Access | `#/acces` |
| Link devices: QR code and link, request by code, “Invite a device…” | Access, “Add a device”, “Invite remotely” | `#/acces/ajouter`, `/code`, `/lien`, `/invite` |
| Link devices: current invitations | Access, further down the page | `#/acces` |
| KyberNow account | Access, “Accounts and lending” | `#/acces/compte` |
| Users | Access, “Accounts and lending” | `#/acces/utilisateurs` |
| System: Admin password | Security | `#/securite/mot-de-passe` |
| Lending: friends, time slots, recent loans, link | Access, “Lending” | `#/acces/pret`, `/nouveau`, `/<friend>`, `/<friend>/lien` |
| Lending: state, one-time code, request, taking back, allowed apps, Steam, first name, duration, turning off | “Lend now” (from Home and Lending) | `#/acces/pret/maintenant` |
| Overview: screen preview, session details, last session | Home, further down the page | `#/` |
| Overview: sharing a screen, guests, controllers and keyboard | “Show a screen” | `#/partage` |
| Overview: activity feed | “All events”, by kind and by day | `#/evenements` |
| Link Devices: “Away from home”, relay | Network | `#/reseau` |
| Link Devices: remote Admin and its keys | Security, “Remote Admin” | `#/securite`, `#/securite/cles` |
| Link Devices: games and apps on Link's home | Troubleshooting, “Picture and sound” | `#/depannage/image` |
| Picture and sound: virtual display, HDR, sound, controls | Troubleshooting, “Picture and sound” | `#/depannage/image` |
| Picture and sound: virtual microphone | Troubleshooting, “Advanced settings” | `#/depannage/avance` |
| Recordings | Troubleshooting, “Recordings” | `#/depannage/videos` |
| System: waking computers, network card, addresses, ports | Network | `#/reseau` |
| System: updates, channel, sleep, startup, icon, language, graphics card | Troubleshooting, “Station and updates” | `#/depannage/ordinateur` |
| System: restart, stop, roll back | Troubleshooting | `#/depannage` |
| System: logs, level of detail | Troubleshooting, “Log” | `#/depannage/journal` |
| System: encoder, capture, PyroWave, minimum bitrate, port, file | Troubleshooting, “Advanced settings” | `#/depannage/avance` |

Every old address, tabs included (`#/appareils`, `#/image-son/son`, `#/settings`…), opens the page that replaced it (`routes.ts`).

## What the page guarantees

- **“Accept” targets the device shown**: one card per request, with its code, system, address and time left. A request keeps its place as long as it lives; a click just as another one takes its place doesn't count. A new code is a new request, to be accepted again. The rights step only opens once the code has been compared.
- **A frozen Station shows**: a read waits 15 s at most (the status, 5 s), a write 3 min, then “The Station isn't answering”; installing an update, which downloads first, has no limit.
- **What you type in “Advanced settings” is kept** from page to page while you stay signed in (`drafts.svelte.ts`).
- **A question is asked in place**, under its command, never in a browser window (`Confirm.svelte`).
- **An older or newer Station**: a part missing from Admin's answer is not shown. No route has changed; `POST /api/login` adds `left` (tries left) and `seconds` (wait) to its refusal.
- **No right changes**: the Station decides and checks, the page shows its answer.
- **What a Station can't do yet is not shown**: the direct connection (`relay.direct`), choosing the controller driver (`computer.pads`) and whether another computer is online (`waking.computers[].online`) appear when Admin's answer carries them.
- **The page only loads its own files**: a strict security policy (`assets.rs`) forbids any other site and any code written in the page.
- French and English, light and dark following the system, keyboard, screen reader, 320 points wide, reduced motion.

## The code

`server/web/src/admin`: one page per file, `routes.ts` (addresses), `nav.svelte.ts` (the page follows the address), `data.svelte.ts` (what comes from Admin, read again while the page is visible), `look.ts` (how a device or a moment is written), `admin.css` (the mock-ups' pages). Shared components: `apps/cristal`. Texts: `apps/core/src/i18n/ecrans/admin.*.json`, and `cristal` in `server/web/src/lib/i18n` for what the mock-ups do not show.

What the pages guarantee, played in Chrome: `node server/web/tests/comportement.mjs`. Comparing with the mock-ups: `cd tests/maquettes && node banc.mjs essaie admin`. The showcase (`vitrine.ts`, `vitrine-scenes.ts`) gives the real pages fake answers; it is never shipped.
