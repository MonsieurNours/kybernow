// L'accueil : les six cases du code. Le champ reste un vrai champ, posé dessus ; sans ce script, il
// se montre tel quel. Rien n'est chargé ni envoyé ici : le formulaire part comme les autres.
(() => {
  "use strict";
  document.documentElement.classList.add("js");
  addEventListener("DOMContentLoaded", () => {
    const input = document.getElementById("code");
    if (!input) return;
    const cells = document.querySelectorAll(".r-saisie .code i:not(.esp)");
    const show = () => {
      const digits = input.value.replace(/\D/g, "").slice(0, 6);
      if (input.value !== digits) input.value = digits;
      cells.forEach((cell, i) => (cell.textContent = digits[i] || ""));
    };
    input.addEventListener("input", show);
    show();
    const wait = (on) => {
      document.querySelector(".r-public").classList.toggle("attend", on);
      input.form.hidden = on;
      document.querySelector(".r-relie").hidden = !on;
    };
    const wrong = (text) => {
      document.querySelector(".r-saisie").classList.add("faux");
      document.getElementById("r-err").textContent = text;
      input.focus();
    };
    let late;
    input.form.addEventListener("submit", (event) => {
      if (input.value.length === 6) {
        clearTimeout(late);
        // Rien ne s'est ouvert : le formulaire revient, avec le code.
        late = setTimeout(() => { wait(false); wrong(input.dataset.late); }, 8000);
        return void setTimeout(() => { wait(true); document.querySelector(".r-relie").focus(); });
      }
      event.preventDefault();
      wrong(input.dataset.short);
    });
    // Revenir en arrière rend le formulaire, pas l'attente.
    addEventListener("pageshow", (event) => { if (event.persisted) { clearTimeout(late); wait(false); } show(); });
  });
})();
