/** Quantos pixels vale um passo do contorno lido do SVG, e quantos ele ocupa na tela: a água é vista mais de longe. */
const CELL = 10;
const STEP = 6;
const FRAME = 1000 / 30;

/** Uma camada da água: a cor e até onde ela vai em cada linha. */
export interface Layer { color: string; edge: number[] }

/** Lê do SVG o contorno de cada camada, de cima para baixo. O desenho se repete no fim. */
export function parseLayers(svg: string): Layer[] {
  return [...svg.matchAll(/fill="([^"]+)" d="M([^"]+)"/g)].map(([, color, path]) => {
    const edge: number[] = [];
    let last = 0;
    for (const point of path.replace("Z", "").split("L")) {
      const [x, y] = point.trim().split(/\s+/).map(Number);
      // Cada linha é um traço reto para baixo. Os traços para o lado só ligam uma linha na outra.
      if (y > last) edge.push(x / CELL);
      if (y < last) break;
      last = y;
    }
    return { color, edge };
  });
}

/** Quantos passos a beira anda. As camadas de trás chegam um pouco depois. */
export function drift(time: number, row: number, layer: number): number {
  const late = time - layer * 0.35;
  return 1.1 * Math.sin(late * 1.1 - row * 0.16) + 0.7 * Math.sin(late * 1.9 + row * 0.37);
}

/** O contorno sem os degraus: cada linha vira a média das vizinhas, e o fim se emenda no começo. */
export function soften(edge: readonly number[]): number[] {
  const weights = [0.06, 0.24, 0.4, 0.24, 0.06];
  return edge.map((_, row) => weights.reduce((sum, weight, k) => sum + weight * edge[(row + k - 2 + edge.length) % edge.length], 0));
}

export async function startShore(shore: HTMLElement): Promise<() => void> {
  const [pages, article] = await Promise.all(["wave-pages", "wave-article"].map(async (name) => {
    const response = await fetch(`/static/img/${name}.svg`);
    if (!response.ok) throw new Error(`água: ${response.status}`);
    return parseLayers(await response.text()).map(({ color, edge }) => ({ color, edge: soften(edge) }));
  }));
  const canvas = document.createElement("canvas");
  const context = canvas.getContext("2d");
  if (!context) throw new Error("canvas 2d indisponível");

  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  let layers = pages;
  let time = 0;
  let sharp = 1;

  /** Só o trecho à vista, com uma folga para a rolagem. */
  const draw = () => {
    const box = shore.getBoundingClientRect();
    const height = canvas.height / sharp;
    const top = Math.max(0, -box.top - innerHeight / 2);
    const bottom = Math.min(height, innerHeight * 1.5 - box.top);
    context.setTransform(sharp, 0, 0, sharp, 0, 0);
    context.clearRect(0, 0, canvas.width, height);
    if (bottom <= top) return;
    const first = Math.floor(top / STEP) - 1;
    const last = Math.ceil(bottom / STEP) + 1;
    /** Uma linha curva de cima a baixo. `shift` a leva para o lado, em pixels. */
    const trace = (edge: readonly number[], layer: number, shift = 0) => {
      const at = (row: number) => edge[((row % edge.length) + edge.length) % edge.length] * CELL + shift + (calm.matches ? 0 : drift(time, row * (STEP / CELL), layer) * CELL);
      context.lineTo(at(first), first * STEP);
      for (let row = first; row < last; row++) {
        const x = at(row);
        context.quadraticCurveTo(x, row * STEP, (x + at(row + 1)) / 2, (row + 0.5) * STEP);
      }
    };
    layers.forEach(({ color, edge }, index) => {
      context.fillStyle = color;
      context.beginPath();
      context.moveTo(0, first * STEP);
      trace(edge, layers.length - 1 - index);
      context.lineTo(0, last * STEP);
      context.fill();
    });
    // Dois fios de espuma dentro da água clara, que se abrem e se fecham.
    const inner = layers[layers.length - 2];
    context.strokeStyle = "#FFFFFF";
    context.lineJoin = "round";
    for (const [shift, width] of [[-14, 2.5], [-30, 1.5]] as const) {
      context.lineWidth = width;
      context.setLineDash([46, 18, 90, 26]);
      context.lineDashOffset = -time * 6 + shift * 3;
      context.beginPath();
      trace(inner.edge, 2, shift);
      context.stroke();
    }
    context.setLineDash([]);
  };

  const refresh = () => {
    const height = shore.clientHeight;
    if (!height) return;
    // Na notícia aberta, a beira da água é outra e um pouco mais larga.
    const reading = document.body.classList.contains("reading");
    layers = reading ? article : pages;
    // Uma folga na direita, para a espuma ter até onde ir.
    const width = ((reading ? 22 : 21) + 2) * CELL;
    // O canvas tem um limite de altura: numa página enorme, ele perde um pouco de definição.
    sharp = Math.min(devicePixelRatio, 16000 / height);
    const [columns, rows] = [Math.ceil(width * sharp), Math.ceil(height * sharp)];
    if (canvas.width !== columns || canvas.height !== rows) {
      canvas.width = columns;
      canvas.height = rows;
      canvas.style.width = `${width}px`;
      canvas.style.height = `${rows / sharp}px`;
      canvas.style.right = "-20px";
    }
    draw();
  };

  let visible = true;
  let request = 0;
  let before = 0;
  const step = (now: number) => {
    request = requestAnimationFrame(step);
    if (now - before < FRAME - 4) return;
    time += Math.min(now - before, 250) / 1000;
    before = now;
    draw();
  };
  const update = () => {
    cancelAnimationFrame(request);
    const running = visible && !document.hidden && !calm.matches;
    shore.dataset.beach = running ? "running" : "paused";
    if (running) { before = performance.now(); request = requestAnimationFrame(step); } else draw();
  };

  shore.append(canvas);
  refresh();
  update();
  new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; update(); }).observe(shore);
  new ResizeObserver(refresh).observe(shore);
  document.addEventListener("visibilitychange", update);
  calm.addEventListener("change", update);
  // Parada, a água não se redesenha sozinha, e a rolagem traz um trecho ainda vazio.
  addEventListener("scroll", () => { if (calm.matches) draw(); }, { passive: true });
  return refresh;
}
