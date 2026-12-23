import { startBeach } from "./beach/beach.ts";
import { $, calm } from "./dom.ts";

/** Liga a praia do topo. Devolve a função que a ajusta quando a página muda. */
export function setUpScenery(): () => void {
  const scene = $(".scene")!;
  let refresh = () => {};
  startBeach(scene).then((ready) => { refresh = ready; }, (error: unknown) => {
    // Sem a praia viva, fica a imagem parada.
    console.warn("A praia ficou parada:", error);
    scene.classList.add("still");
    setUpParallax(scene);
  });
  return () => refresh();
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
