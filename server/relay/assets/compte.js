// L'espace du compte. Sans ce script, « Copier » reste caché et le texte se sélectionne ; les panneaux
// s'ouvrent et se ferment par leurs liens.
(() => {
  "use strict";
  const copy = () => {
    if (!navigator.clipboard) return;
    for (const button of document.querySelectorAll("[data-copy]")) {
      button.hidden = false;
      const label = button.querySelector("span");
      const before = label.textContent;
      button.addEventListener("click", async () => {
        try {
          await navigator.clipboard.writeText(button.dataset.copy);
          label.textContent = button.dataset.copied;
          setTimeout(() => (label.textContent = before), 2500);
        } catch (_) {}
      });
    }
  };

  // Un panneau ouvert : le focus y entre et y reste, Échap le ferme, puis le focus revient au bouton.
  const current = () => document.querySelector(".w-pan:target") || document.querySelector(".w-pan.ouvert");
  const reachable = (panel) =>
    [...panel.querySelectorAll("a[href],button,input,select,textarea,summary")].filter((e) => !e.disabled && e.type !== "hidden" && e.getClientRects().length);
  let shown = null;
  let opener = null;
  let top = 0;
  const sync = () => {
    const panel = current();
    if (panel === shown) return;
    const left = shown;
    shown = panel;
    if (panel) {
      panel.setAttribute("aria-modal", "true");
      if (!panel.contains(document.activeElement)) panel.focus({ preventScroll: true });
    } else if (left) {
      scrollTo(0, top);
      const back = opener && opener.isConnected ? opener : document.querySelector(`a[href="#${left.id}"]`);
      if (back) back.focus({ preventScroll: true });
      opener = null;
    }
  };
  addEventListener("click", (event) => {
    const link = event.target.closest && event.target.closest('a[href^="#"]');
    if (!link) return;
    top = scrollY;
    if (!link.closest(".w-pan")) opener = link;
  });
  addEventListener("keydown", (event) => {
    const panel = current();
    if (!panel || event.defaultPrevented) return;
    if (event.key === "Escape") {
      event.preventDefault();
      return void panel.querySelector("header a").click();
    }
    if (event.key !== "Tab") return;
    const list = reachable(panel);
    const [first, last] = [list[0], list[list.length - 1]];
    const at = document.activeElement;
    const inside = panel.contains(at) && at !== panel;
    const next = event.shiftKey ? (!inside || at === first ? last : null) : !inside || at === last ? first : null;
    if (next) {
      event.preventDefault();
      next.focus();
    }
  });
  addEventListener("hashchange", sync);
  addEventListener("DOMContentLoaded", () => {
    copy();
    sync();
  });
})();
