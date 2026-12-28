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
| Lending, Picture and sound, Recordings, “Away from home”, System | still in their old design, opened from the new bar | `#/acces/pret`, `#/reseau`, `#/securite`, `#/depannage`, `#/ancien/…` |

The old addresses (`#/appareils`, `#/compte`, `#/utilisateurs`…) open the page that replaced them.

## What the page guarantees

- **A question is asked in place**, under its command, never in a browser window (`Confirm.svelte`).
- **An older or newer Station**: a part missing from Admin's answer is not shown. No route has changed; `POST /api/login` adds `left` (tries left) and `seconds` (wait) to its refusal.
- **No right changes**: the Station decides and checks, the page shows its answer.
- French and English, light and dark following the system, keyboard, screen reader, 320 points wide, reduced motion.

## The code

`server/web/src/admin`: one page per file, `nav.svelte.ts` (addresses), `data.svelte.ts` (what comes from Admin, read again while the page is visible), `look.ts` (how a device or a moment is written), `admin.css` (the mock-ups' pages). Shared components: `apps/cristal`. Texts: `apps/core/src/i18n/ecrans/admin.*.json`, and `cristal` in `server/web/src/lib/i18n` for what the mock-ups do not show.

Comparing with the mock-ups: `cd tests/maquettes && node banc.mjs essaie admin`. The showcase (`vitrine.ts`, `vitrine-scenes.ts`) gives the real pages fake answers; it is never shipped.
