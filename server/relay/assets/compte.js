// L'espace du compte : « Copier » à côté d'un lien ou d'un jeton montré une seule fois. Sans ce
// script, le bouton reste caché et le texte se sélectionne.
(() => {
  "use strict";
  if (!navigator.clipboard) return;
  addEventListener("DOMContentLoaded", () => {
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
  });
})();
