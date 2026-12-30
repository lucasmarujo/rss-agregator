import { readAnswer, Refused } from "./answer.ts";
import { $ } from "./dom.ts";
import { t } from "./lang.ts";
import { forget } from "./navigate.ts";
import { say } from "./notice.ts";

type Method = "POST" | "PUT" | "DELETE";

const FAILED = t("Não deu para falar com o site. Confira a internet e tente de novo.", "We could not reach the site. Check your connection and try again.");

/** Pede ao site para mudar algo na conta. As páginas já buscadas ficam velhas e são esquecidas. */
export async function send(method: Method, path: string, body?: object): Promise<unknown> {
  let response: Response;
  try {
    response = await fetch(path, {
      method,
      headers: body && { "Content-Type": "application/json" },
      body: body && JSON.stringify(body),
    });
  } catch {
    throw new Refused(FAILED);
  }
  // Quem não está mais conectado é mandado para a página de entrar.
  if (response.redirected) {
    location.href = response.url;
    throw new Refused(t("Sua sessão terminou. Entre de novo.", "Your session has ended. Sign in again."));
  }
  const answer = await readAnswer(response);
  forget();
  return answer;
}

/** Faz a mudança e mostra em `place` o motivo, se ela não der certo. Devolve se deu. */
export async function attempt(place: HTMLElement, action: () => Promise<void>): Promise<boolean> {
  try {
    await action();
    return true;
  } catch (error) {
    if (!(error instanceof Refused)) console.error(error);
    say(place, error instanceof Refused ? error.message : FAILED);
    return false;
  }
}

/** Igual a `attempt`, com o botão de enviar parado enquanto isso, para um segundo clique não repetir o pedido. */
export async function submit(form: HTMLFormElement, place: HTMLElement, action: () => Promise<void>): Promise<void> {
  await once($('[type="submit"]', form)!, place, action);
}

/** Igual a `submit`, para um botão que não envia um formulário. */
export async function once(button: HTMLElement, place: HTMLElement, action: () => Promise<void>): Promise<void> {
  if (button.getAttribute("aria-disabled") === "true") return;
  // Um botão desligado de verdade perderia o foco do teclado.
  button.setAttribute("aria-disabled", "true");
  await attempt(place, action);
  button.removeAttribute("aria-disabled");
}
