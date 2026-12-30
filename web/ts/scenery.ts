import { startBeach } from "./beach/beach.ts";
import { startShore } from "./beach/shore.ts";
import { $, calm } from "./dom.ts";

/** Liga a praia do topo e a água lateral. Devolve a função que ajusta as duas quando a página ou o estilo mudam. */
export function setUpScenery(): () => void {
  const scene = $(".scene")!;
  const shore = $(".shore")!;
  let refreshBeach = () => {};
  let refreshShore = () => {};
  startBeach(scene).then((refresh) => { refreshBeach = refresh; }, (error: unknown) => {
    // Sem a praia viva, fica a imagem parada.
    console.warn("A praia ficou parada:", error);
    scene.classList.add("still");
    setUpParallax(scene);
  });
  startShore(shore).then((refresh) => { refreshShore = refresh; }, (error: unknown) => {
    console.warn("A água lateral ficou parada:", error);
    shore.classList.add("still");
  });
  const refresh = () => { refreshBeach(); refreshShore(); };
  new MutationObserver(refresh).observe(document.documentElement, { attributeFilter: ["data-style"] });
  return refresh;
}

/** A onda e o polvo descem um pouco com a rolagem, então parecem mais lentos que o texto. */
function setUpParallax(scene: HTMLElement): void {
  const layer = $(".scene-move", scene)!;
  const move = () => {
    const offset = calm.matches ? 0 : Math.min(scrollY, scene.offsetHeight) * 0.18;
    layer.style.transform = `translate3d(0, ${Math.round(offset)}px, 0)`;
  };
  addEventListener("scroll", () => requestAnimationFrame(move), { passive: true });
  move();
}
