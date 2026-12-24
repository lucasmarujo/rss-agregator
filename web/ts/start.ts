// Roda antes de a página aparecer, para ela não piscar com as cores erradas.
(() => {
  const root = document.documentElement;
  /** O primeiro valor de cada lista é o que vale para quem nunca escolheu. */
  const options: Record<PrefKey, string[]> = { mode: ["system", "light", "dark"] };
  const YEAR = 60 * 60 * 24 * 365;

  const get = (key: PrefKey) => {
    const saved = document.cookie.split("; ").find((item) => item.startsWith(`${key}=`))?.slice(key.length + 1);
    return saved !== undefined && options[key].includes(saved) ? saved : options[key][0];
  };
  const apply = () => {
    const mode = get("mode");
    if (root.dataset.mode !== mode) root.dataset.mode = mode;
  };

  window.prefs = {
    get,
    save(key, value) {
      document.cookie = `${key}=${value}; path=/; max-age=${YEAR}; samesite=lax`;
      // Com os cookies bloqueados, a escolha vale até a página ser recarregada.
      root.dataset[key] = value;
    },
  };
  // Avisa o CSS que há JavaScript: a praia viva entra no lugar da imagem parada.
  root.classList.add("js");
  apply();
  // A escolha pode ter mudado em outra aba, ou a página voltou do histórico.
  addEventListener("pageshow", (event) => { if (event.persisted) apply(); });
  addEventListener("focus", () => { if (/(^|; )mode=/.test(document.cookie)) apply(); });
})();
