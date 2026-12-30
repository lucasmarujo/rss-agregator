import { $ } from "./dom.ts";
import { t } from "./lang.ts";

/** Só alguns navegadores avisam que dá para instalar, então o TypeScript não traz este tipo. */
interface InstallPrompt extends Event { prompt(): Promise<unknown> }

let installPrompt: InstallPrompt | null = null;
let installed = matchMedia("(display-mode: standalone)").matches;

// O aviso pode chegar antes de a pessoa abrir as Configurações.
addEventListener("beforeinstallprompt", (event) => {
  event.preventDefault();
  installPrompt = event as InstallPrompt;
});
addEventListener("appinstalled", () => {
  installed = true;
  showInstalled();
});

function showInstalled(): void {
  const button = $("#install");
  if (!button || !installed) return;
  button.hidden = true;
  $("#install-about")!.textContent = t("Já instalado neste aparelho", "Already installed on this device");
}

export function setUpInstall(): void {
  showInstalled();
  $("#install")!.addEventListener("click", () => {
    if (!installPrompt) {
      $("#install-about")!.textContent = t("Abra o menu do navegador e escolha instalar ou adicionar à tela inicial", "Open the browser menu and choose install or add to home screen");
      return;
    }
    // Cada aviso do navegador só abre a pergunta uma vez.
    void installPrompt.prompt();
    installPrompt = null;
  });
}
