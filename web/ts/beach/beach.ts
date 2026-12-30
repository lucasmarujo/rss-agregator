import { ACTOR_RATE, actorsAt, drawActors, type Stage } from "./actors.ts";
import { loadArt, type Art } from "./art.ts";
import { castFor, unitFor, type Cast, type Style } from "./cast.ts";
import { drawFading, type Edges } from "./fade.ts";
import { HERMES, loadHermes, rideAt, surfingSheet } from "./hermes.ts";
import { Sea, type Palette } from "./sea.ts";
import { loadSheets, type Mode } from "./sprites.ts";
import { buildWorld } from "./world.ts";

const FRAME = 1000 / 10;
/** Os personagens são redesenhados mais vezes que o mar, para andarem sem trancos. */
const CROWD_FRAME = 1000 / 30;
/** Coluna da arte em que a areia livre acaba e começa a parte que a espuma molha, em quadradinhos. */
const SAND_END = 76;
/** Até que coluna da arte a espuma chega, na altura das abas, quando a onda sobe. A cada duas linhas que a arte sobe, ela chega uma coluna depois. */
const MENU_FOAM = 66;
/** Instante em que a cena começa, e que fica para quem prefere a cena parada: espuma no alto. */
const STILL_TIME = 8.2;
/** O quadro dos personagens na cena parada: Octo lendo e ninguém cortado pela borda. */
const STILL_FRAME = 12;

const PALETTES: Record<Mode, Palette> = {
  light: { wet: [212, 181, 130], shade: [134, 168, 255], lift: [0, 1, 0] },
  dark: { wet: [31, 36, 56], shade: [94, 146, 255], lift: [5, 5, 9] },
};
/** Quanto dura a mistura das cores quando o modo muda com a praia à vista. */
const FADE = 600;

export interface Layout { cell: number; columns: number; rows: number; offsetX: number; offsetY: number; fadeTop: boolean }

/**
 * O quadradinho quase não cresce com a tela: quem tem mais espaço vê mais praia.
 * `floor` é a altura até onde a cena fica livre. No Jornal, a folha cobre o resto.
 * A onda começa depois do texto da manchete e das abas, que terminam em `textRight` e `menuRight`.
 */
export function layoutFor(width: number, height: number, textRight: number, floor = height, menuRight = 0): Layout {
  const wide = width > 1100;
  const cell = width > 2600 ? 8 : width >= 1200 ? 6 : 4;
  const columns = Math.ceil(width / cell);
  const rows = Math.ceil(height / cell);
  // Com a folha na frente, a arte sobe para a crista da onda ficar no espaço livre.
  const offsetY = floor < height ? Math.round((floor * 0.6) / cell) - 52 : 0;
  const offsetX = wide
    ? Math.max(Math.round(columns / 2) - 88, Math.ceil(textRight / cell) + 4 - SAND_END, Math.ceil(menuRight / cell) + 2 - MENU_FOAM + Math.ceil(offsetY / 2))
    : Math.max(4 - SAND_END, Math.round(columns * 0.62) - 121);
  return { cell, columns, rows, offsetX, offsetY, fadeTop: !wide };
}

/** Liga a praia e devolve a função que a ajusta quando a página ou o estilo mudam. */
export async function startBeach(scene: HTMLElement): Promise<() => void> {
  const root = document.documentElement;
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const modeNow = (): Mode => root.dataset.mode === "dark" ? "dark" : "light";
  const canvas = document.createElement("canvas");
  canvas.className = "beach-sea";
  const crowd = document.createElement("canvas");
  crowd.className = "beach-crowd";
  const context = canvas.getContext("2d");
  const crowdContext = crowd.getContext("2d");
  if (!context || !crowdContext) throw new Error("canvas 2d indisponível");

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
  // Se um desenho faltar, o mar continua, só que sem os personagens.
  const figures = Promise.all([loadSheets(), loadHermes()]).catch((error: unknown) => {
    console.warn("A praia ficou sem os personagens:", error);
    return null;
  });
  let art = await artFor(mode);
  // A largura das abas depende da letra.
  await document.fonts.ready;
  const drawings = await figures;
  let layout: Layout;
  let cast: Cast;
  let stage: Stage;
  let sea: Sea | null = null;
  /** O mar com as cores de antes, enquanto as novas entram. */
  let old: { sea: Sea; start: number } | null = null;
  let size = "";
  let time = STILL_TIME;
  /** O relógio dos personagens anda entre um quadro do mar e outro. */
  let clock = 0;
  let crowdDrawn = 0;
  let shifts = "";
  const pointer = { x: -99, y: -99, force: 0 };
  const floor = scene.querySelector<HTMLElement>(".scene-floor");
  const styleNow = (): Style => (root.dataset.style === "jornal" ? "jornal" : "orla");
  const sizeNow = () => `${scene.clientWidth} ${scene.clientHeight} ${floor?.offsetTop} ${styleNow()} ${devicePixelRatio} ${Object.values(heroNow())}`;
  /** O tamanho do texto da Orla e quanto ele subiu, que o CSS calcula pela altura da janela. */
  function heroNow() {
    const styles = getComputedStyle(scene);
    const pixels = (name: string) => parseFloat(styles.getPropertyValue(name)) || 0;
    return { unit: pixels("--hero-t"), rise: pixels("--hero-rise") };
  }

  function build(): void {
    size = sizeNow();
    const height = scene.clientHeight;
    const free = Math.min(height, floor?.offsetTop ?? height);
    const right = (selector: string) => document.querySelector(selector)?.getBoundingClientRect().right ?? 0;
    // No Jornal, a manchete fica na folha, então não disputa espaço com a cena. As abas ficam sobre a areia nos dois estilos.
    const inside = (selector: string) => (free < height ? 0 : right(selector));
    layout = layoutFor(scene.clientWidth, height, inside(".lead"), free, right(".menu"));
    const { cell, columns, rows, offsetX } = layout;
    old = null;
    canvas.width = columns;
    canvas.height = rows;
    canvas.style.width = `${columns * cell}px`;
    canvas.style.height = `${rows * cell}px`;
    cast = castFor(styleNow(), scene.clientWidth);
    const full = unitFor(scene.clientWidth);
    // Só a Orla larga tem texto dentro da cena.
    const { unit, rise } = styleNow() === "orla" && !layout.fadeTop ? heroNow() : { unit: full, rise: 0 };
    const pixel = cast.pixel(unit);
    stage = {
      width: scene.clientWidth, height: free, shore: offsetX * cell, button: layout.fadeTop ? 0 : inside(".lead .button"),
      pixel, rise, indent: 72 * (full - unit),
    };
    // Um ponto do canvas por ponto da tela: quem anda pode parar entre dois pixels do desenho.
    crowd.width = Math.ceil(stage.width * devicePixelRatio);
    crowd.height = Math.ceil(height * devicePixelRatio);
    crowd.style.width = `${crowd.width / devicePixelRatio}px`;
    crowd.style.height = `${crowd.height / devicePixelRatio}px`;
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
    drawCrowd();
  }

  /** Hermes na água e, na frente dela, quem está na areia. Tudo desce com a rolagem, junto com a camada em que está. */
  function drawCrowd(): void {
    if (!drawings) return;
    const [sheets, hermes] = drawings;
    const { cell } = layout;
    const { pixel } = stage;
    const { sandShift, seaShift } = moment();
    const scale = pixel * devicePixelRatio;
    crowdDrawn = performance.now();
    crowdContext!.resetTransform();
    crowdContext!.imageSmoothingEnabled = false;
    crowdContext!.clearRect(0, 0, crowd.width, crowd.height);
    // O tempo dela é o do último quadro do mar, para as duas se mexerem no mesmo instante.
    const ride = rideAt(time, art, layout, stage.height / cell);
    const { width, height, board } = HERMES;
    // Só há corte aparente onde a cena acaba no meio da página. No alto da tela e atrás da folha, ela já some sozinha.
    const edges: Edges = {
      top: layout.fadeTop ? 0 : null,
      bottom: stage.height < scene.clientHeight ? null : Math.floor(stage.height / pixel),
    };
    const x = Math.round((ride.x * cell) / pixel) - board[0];
    const y = Math.round(((ride.y + seaShift) * cell) / pixel) - board[1];
    crowdContext!.setTransform(scale, 0, 0, scale, Math.round(x * scale) - x * scale, Math.round(y * scale) - y * scale);
    drawFading(crowdContext!, edges, x, y, width, height, (at) => at.drawImage(hermes, surfingSheet(time) * width, 0, width, height, 0, 0, width, height));
    crowdContext!.resetTransform();
    const frame = calm.matches ? STILL_FRAME : clock * ACTOR_RATE;
    drawActors(crowdContext!, sheets, actorsAt(cast, stage, frame, Math.round((sandShift * cell) / pixel)), mode, scale);
  }

  // O relógio só anda com a praia à vista.
  let visible = true;
  let request = 0;
  let before = 0;
  let latest = 0;
  const step = (now: number) => {
    request = requestAnimationFrame(step);
    const passed = now - before;
    clock += Math.min(now - latest, 250) / 1000;
    latest = now;
    if (!sea) return;
    if (passed >= FRAME - 4) {
      before = now;
      time += Math.min(passed, 250) / 1000;
      pointer.force *= 0.9;
      draw();
    } else {
      const next = moment();
      if (old || shifts !== `${next.sandShift} ${next.seaShift}`) draw();
      else if (now - crowdDrawn >= CROWD_FRAME - 4) drawCrowd();
    }
  };
  const update = () => {
    cancelAnimationFrame(request);
    request = 0;
    const running = visible && !document.hidden && !calm.matches;
    scene.dataset.beach = running ? "running" : "paused";
    if (running) { before = latest = performance.now(); request = requestAnimationFrame(step); }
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
  scene.append(canvas, crowd);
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
  new MutationObserver(changeMode).observe(root, { attributeFilter: ["data-mode"] });
  // O modo pode ter mudado enquanto as imagens carregavam.
  void changeMode();
  return refresh;
}
