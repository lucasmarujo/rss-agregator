import { loadArt } from "./art.ts";
import { Sea, type Palette } from "./sea.ts";
import { buildWorld } from "./world.ts";

const FRAME = 1000 / 10;
/** Coluna da arte onde a areia ainda está livre, logo antes da espuma. */
const FREE_SAND_X = 76;
/** Instante escolhido para quem prefere a cena parada: espuma no alto. */
const STILL_TIME = 8.2;

const PALETTE: Palette = { wet: [31, 36, 56], shade: [94, 146, 255], lift: [5, 5, 9] };

export interface Layout { cell: number; columns: number; rows: number; offsetX: number; fadeTop: boolean }

/** O quadradinho quase não cresce com a tela: quem tem mais espaço vê mais praia. */
export function layoutFor(width: number, height: number, textRight: number): Layout {
  const wide = width > 1100;
  const cell = width > 2600 ? 8 : width >= 1200 ? 6 : 4;
  const columns = Math.ceil(width / cell);
  const rows = Math.ceil(height / cell);
  const offsetX = wide
    ? Math.max(Math.round(columns / 2) - 88, Math.ceil(textRight / cell) + 4 - FREE_SAND_X)
    : Math.max(4 - FREE_SAND_X, Math.round(columns * 0.62) - 121);
  return { cell, columns, rows, offsetX, fadeTop: !wide };
}

/** Liga a praia e devolve a função que a ajusta quando a página muda. */
export async function startBeach(scene: HTMLElement): Promise<() => void> {
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const canvas = document.createElement("canvas");
  canvas.className = "beach-sea";
  const context = canvas.getContext("2d");
  if (!context) throw new Error("canvas 2d indisponível");

  const art = await loadArt("/static/img/sea-dark.jpg");
  let layout: Layout;
  let sea: Sea | null = null;
  let size = "";
  let time = STILL_TIME;
  let shifts = "";
  const pointer = { x: -99, y: -99, force: 0 };
  const sizeNow = () => `${scene.clientWidth} ${scene.clientHeight}`;

  function build(): void {
    size = sizeNow();
    const text = document.querySelector(".lead")?.getBoundingClientRect();
    layout = layoutFor(scene.clientWidth, scene.clientHeight, text?.right ?? 0);
    const { cell, columns, rows, offsetX } = layout;
    canvas.width = columns;
    canvas.height = rows;
    canvas.style.width = `${columns * cell}px`;
    canvas.style.height = `${rows * cell}px`;
    sea = new Sea(buildWorld(art, columns, rows, offsetX, PALETTE.lift), PALETTE, columns, rows);
    // Alguns quadros antes do primeiro, para a areia já começar molhada onde a espuma passou.
    for (let k = 12; k > 0; k--) sea.draw({ ...moment(), time: time - k * 0.2 });
    draw();
  }

  function moment() {
    const scrolled = calm.matches ? 0 : Math.min(Math.max(0, scrollY), scene.offsetHeight);
    return {
      time, pointer, fadeTop: layout.fadeTop,
      sandShift: Math.round((scrolled * 0.1) / layout.cell),
      seaShift: Math.round((scrolled * 0.17) / layout.cell),
      gone: scrolled / scene.offsetHeight,
    };
  }

  function draw(): void {
    if (!sea) return;
    const now = moment();
    shifts = `${now.sandShift} ${now.seaShift}`;
    sea.draw(now);
    context!.putImageData(sea.pixels, 0, 0);
  }

  // O relógio só anda com a praia à vista.
  let visible = true;
  let request = 0;
  let before = 0;
  const step = (now: number) => {
    request = requestAnimationFrame(step);
    const passed = now - before;
    if (!sea) return;
    if (passed >= FRAME - 4) {
      before = now;
      time += Math.min(passed, 250) / 1000;
      pointer.force *= 0.9;
      draw();
    } else {
      const next = moment();
      if (shifts !== `${next.sandShift} ${next.seaShift}`) draw();
    }
  };
  const update = () => {
    cancelAnimationFrame(request);
    request = 0;
    const running = visible && !document.hidden && !calm.matches;
    scene.dataset.beach = running ? "running" : "paused";
    if (running) { before = performance.now(); request = requestAnimationFrame(step); }
  };

  /** Fora de Hoje a cena não aparece, então não há o que montar. */
  const refresh = () => { if (scene.clientHeight > 0 && size !== sizeNow()) build(); };
  refresh();
  scene.append(canvas);
  update();

  new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; update(); }).observe(scene);
  document.addEventListener("visibilitychange", update);
  calm.addEventListener("change", () => { draw(); update(); });
  addEventListener("pointermove", (event) => {
    if (event.pointerType === "touch" || !sea) return;
    const box = scene.getBoundingClientRect();
    pointer.x = (event.clientX - box.left) / layout.cell;
    pointer.y = (event.clientY - box.top) / layout.cell;
    pointer.force = Math.min(1, pointer.force + 0.12);
  }, { passive: true });
  new ResizeObserver(refresh).observe(scene);
  return refresh;
}
