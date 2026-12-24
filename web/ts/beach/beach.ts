import { loadArt, type Art } from "./art.ts";
import { drawOctopus, loadOctopus, octopusCanvas, poseAt, SPRITE_HEIGHT, SPRITE_WIDTH } from "./octopus.ts";
import { Sea, type Palette } from "./sea.ts";
import { buildWorld } from "./world.ts";

const FRAME = 1000 / 10;
/** Canto do polvo dentro da arte, em quadradinhos: na areia, logo antes da espuma. */
const OCTOPUS_X = 76;
const OCTOPUS_Y = 43;
/** Instante escolhido para quem prefere a cena parada: espuma no alto e olhos abertos. */
const STILL_TIME = 8.2;

type Mode = "light" | "dark";
const PALETTES: Record<Mode, Palette & { shadow: string }> = {
  light: { wet: [212, 181, 130], shade: [134, 168, 255], lift: [0, 1, 0], shadow: "#B8955A" },
  dark: { wet: [31, 36, 56], shade: [94, 146, 255], lift: [5, 5, 9], shadow: "#070709" },
};
/** Quanto dura a mistura das cores quando o modo muda com a praia à vista. */
const FADE = 600;

export interface Layout { cell: number; columns: number; rows: number; offsetX: number; offsetY: number; fadeTop: boolean }

/**
 * O quadradinho quase não cresce com a tela: quem tem mais espaço vê mais praia.
 * `floor` é a altura até onde a cena fica livre. No Jornal, a folha cobre o resto, e o polvo fica acima dela.
 */
export function layoutFor(width: number, height: number, textRight: number, floor = height): Layout {
  const wide = width > 1100;
  const cell = width > 2600 ? 8 : width >= 1200 ? 6 : 4;
  const columns = Math.ceil(width / cell);
  const rows = Math.ceil(height / cell);
  const offsetX = wide
    ? Math.max(Math.round(columns / 2) - 88, Math.ceil(textRight / cell) + 4 - OCTOPUS_X)
    : Math.max(4 - OCTOPUS_X, Math.round(columns * 0.62) - 121);
  // O meio do polvo fica um pouco abaixo do meio do espaço livre, por causa do menu.
  const offsetY = floor < height ? Math.round((floor * 0.65) / cell - SPRITE_HEIGHT / 4) - OCTOPUS_Y : 0;
  return { cell, columns, rows, offsetX, offsetY, fadeTop: !wide };
}

/** Liga a praia e devolve a função que a ajusta quando a página ou o estilo mudam. */
export async function startBeach(scene: HTMLElement): Promise<() => void> {
  const root = document.documentElement;
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const darkSystem = matchMedia("(prefers-color-scheme: dark)");
  const modeNow = (): Mode =>
    root.dataset.mode === "dark" || (root.dataset.mode !== "light" && darkSystem.matches) ? "dark" : "light";
  const canvas = document.createElement("canvas");
  canvas.className = "beach-sea";
  const octopus = octopusCanvas();
  const context = canvas.getContext("2d");
  const octopusContext = octopus.getContext("2d");
  if (!context || !octopusContext) throw new Error("canvas 2d indisponível");

  const arts = new Map<Mode, Promise<Art>>();
  const artFor = (wanted: Mode) => {
    let found = arts.get(wanted);
    if (!found) {
      found = loadArt(`/static/img/sea-${wanted}.jpg`);
      found.catch(() => arts.delete(wanted));
      arts.set(wanted, found);
    }
    return found;
  };

  let mode = modeNow();
  let [art, sprite] = await Promise.all([artFor(mode), loadOctopus("/static/img/octopus-reading.svg")]);
  let layout: Layout;
  let sea: Sea | null = null;
  /** O mar com as cores de antes, enquanto as novas entram. */
  let old: { sea: Sea; start: number } | null = null;
  let size = "";
  let time = STILL_TIME;
  let shifts = "";
  const pointer = { x: -99, y: -99, force: 0 };
  const floor = scene.querySelector<HTMLElement>(".scene-floor");
  const sizeNow = () => `${scene.clientWidth} ${scene.clientHeight} ${floor?.offsetTop}`;

  function build(): void {
    size = sizeNow();
    const height = scene.clientHeight;
    const free = Math.min(height, floor?.offsetTop ?? height);
    // No Jornal, a manchete fica na folha, então não disputa espaço com o polvo.
    const text = free < height ? null : document.querySelector(".lead")?.getBoundingClientRect();
    layout = layoutFor(scene.clientWidth, height, text?.right ?? 0, free);
    const { cell, columns, rows, offsetX, offsetY } = layout;
    old = null;
    canvas.width = columns;
    canvas.height = rows;
    canvas.style.width = `${columns * cell}px`;
    canvas.style.height = `${rows * cell}px`;
    octopus.style.width = `${(SPRITE_WIDTH * cell) / 2}px`;
    octopus.style.height = `${((SPRITE_HEIGHT + 2) * cell) / 2}px`;
    octopus.style.left = `${(offsetX + OCTOPUS_X) * cell}px`;
    octopus.style.top = `${(offsetY + OCTOPUS_Y) * cell}px`;
    paint();
  }

  function paint(): void {
    const { columns, rows, offsetX, offsetY } = layout;
    const palette = PALETTES[mode];
    sea = new Sea(buildWorld(art, columns, rows, offsetX, offsetY, palette.lift), palette, columns, rows);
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
    if (old) {
      const amount = (performance.now() - old.start) / FADE;
      if (amount < 1) {
        old.sea.draw(now);
        sea.mix(old.sea, 1 - amount);
      } else {
        old = null;
      }
    }
    context!.putImageData(sea.pixels, 0, 0);
    octopus.style.transform = `translateY(${now.sandShift * layout.cell}px)`;
    drawOctopus(octopusContext!, sprite, calm.matches ? { ...poseAt(0), blink: false, page: null } : poseAt(time), PALETTES[mode].shadow);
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
      if (old || shifts !== `${next.sandShift} ${next.seaShift}`) draw();
    }
  };
  const update = () => {
    cancelAnimationFrame(request);
    request = 0;
    const running = visible && !document.hidden && !calm.matches;
    scene.dataset.beach = running ? "running" : "paused";
    if (running) { before = performance.now(); request = requestAnimationFrame(step); }
  };

  /** Nas páginas internas da Orla a cena não aparece, então não há o que montar. */
  const refresh = () => { if (scene.clientHeight > 0 && size !== sizeNow()) build(); };
  /** Troca as cores da praia. Com ela escondida, a montagem fica para quando Hoje abrir. */
  const changeMode = async () => {
    const next = modeNow();
    if (next === mode) return;
    let loaded: Art;
    try {
      loaded = await artFor(next);
    } catch (error) {
      console.warn("A praia ficou com as cores de antes:", error);
      return;
    }
    if (next !== modeNow() || next === mode) return;
    mode = next;
    art = loaded;
    if (!scene.clientHeight) { size = ""; return; }
    if (!sea) return;
    old = scene.dataset.beach === "running" ? { sea, start: performance.now() } : null;
    paint();
  };
  refresh();
  scene.append(canvas, octopus);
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
  darkSystem.addEventListener("change", changeMode);
  new MutationObserver(changeMode).observe(root, { attributeFilter: ["data-mode"] });
  // O modo pode ter mudado enquanto as imagens carregavam.
  void changeMode();
  return refresh;
}
