// Roda antes de a página aparecer, para ela não piscar com o estilo ou as cores erradas.
(() => {
  const root = document.documentElement;
  /** O primeiro valor de cada lista é o que vale para quem nunca escolheu. */
  const options: Record<PrefKey, string[]> = {
    style: ["orla", "jornal"],
    // Sem escolha, começa com as cores do computador.
    mode: matchMedia("(prefers-color-scheme: dark)").matches ? ["dark", "light"] : ["light", "dark"],
    lang: ["pt", "en"],
    images: ["on", "off"],
    newtab: ["on", "off"],
  };
  const YEAR = 60 * 60 * 24 * 365;

  const saved = (key: PrefKey) => {
    const value = document.cookie.split("; ").find((item) => item.startsWith(`${key}=`))?.slice(key.length + 1);
    return value !== undefined && options[key].includes(value) ? value : undefined;
  };
  /** Cada escolha vira um data-* no <html>. Com os cookies bloqueados, vale até a página ser recarregada. */
  const apply = () => {
    for (const key of Object.keys(options) as PrefKey[]) root.dataset[key] = saved(key) ?? root.dataset[key] ?? options[key][0];
  };

  window.prefs = {
    get: (key) => root.dataset[key]!,
    save(key, value) {
      document.cookie = `${key}=${value}; path=/; max-age=${YEAR}; samesite=lax`;
      root.dataset[key] = value;
    },
  };
  // Avisa o CSS que há JavaScript: a praia viva entra no lugar da imagem parada.
  root.classList.add("js");
  apply();
  // A escolha pode ter mudado em outra aba, ou a página voltou do histórico.
  addEventListener("pageshow", (event) => { if (event.persisted) apply(); });
  addEventListener("focus", apply);
})();
