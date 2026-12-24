const CELL = 10;
const FRAME = 1000 / 10;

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

/** Quantos quadradinhos a beira anda. As camadas de trás chegam um pouco depois. */
export function drift(time: number, row: number, layer: number): number {
  const late = time - layer * 0.35;
  return 1.1 * Math.sin(late * 1.1 - row * 0.16) + 0.7 * Math.sin(late * 1.9 + row * 0.37);
}

export async function startShore(shore: HTMLElement): Promise<() => void> {
  const [pages, article] = await Promise.all(["wave-pages", "wave-article"].map(async (name) => {
    const response = await fetch(`/static/img/${name}.svg`);
    if (!response.ok) throw new Error(`água: ${response.status}`);
    return parseLayers(await response.text());
  }));
  const canvas = document.createElement("canvas");
  const context = canvas.getContext("2d");
  if (!context) throw new Error("canvas 2d indisponível");

  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  let layers = pages;
  let time = 0;
  const draw = () => {
    context.clearRect(0, 0, canvas.width, canvas.height);
    layers.forEach(({ color, edge }, index) => {
      context.fillStyle = color;
      for (let row = 0; row < canvas.height; row++) {
        const move = calm.matches ? 0 : Math.round(drift(time, row, layers.length - 1 - index));
        context.fillRect(0, row, edge[row % edge.length] + move, 1);
      }
    });
  };

  const refresh = () => {
    const height = shore.clientHeight;
    if (!height) return;
    // Na notícia aberta, a beira da água é outra e um pouco mais larga.
    const reading = document.body.classList.contains("reading");
    layers = reading ? article : pages;
    // Dois quadradinhos a mais, para a espuma ter até onde ir.
    const columns = (reading ? 22 : 21) + 2;
    const rows = Math.ceil(height / CELL);
    if (canvas.width !== columns || canvas.height !== rows) {
      canvas.width = columns;
      canvas.height = rows;
      canvas.style.width = `${columns * CELL}px`;
      canvas.style.height = `${rows * CELL}px`;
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
  shore.classList.add("live");
  refresh();
  update();
  new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; update(); }).observe(shore);
  new ResizeObserver(refresh).observe(shore);
  document.addEventListener("visibilitychange", update);
  calm.addEventListener("change", update);
  return refresh;
}
