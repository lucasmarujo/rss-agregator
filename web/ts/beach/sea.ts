import { FOAM, SAND, SHADE, WATER } from "./art.ts";
import { FRAGMENT, VERTEX } from "./shader.ts";
import type { World } from "./world.ts";

export interface Palette {
  wet: readonly number[];
  shade: readonly number[];
  /** As marquinhas na areia seca. */
  mark: readonly number[];
  /** Quanto a areia da arte precisa clarear para chegar na cor lisa da página. */
  lift: readonly number[];
}

export interface Moment {
  /** Segundos desde o começo. O tempo só anda para a frente, então o ciclo não dá salto. */
  time: number;
  /** Quanto as camadas já desceram com a rolagem, em quadradinhos. */
  sandShift: number;
  seaShift: number;
  /** 0 no alto da página e 1 quando o topo saiu da tela. */
  gone: number;
  pointer: { x: number; y: number; force: number };
  fadeTop: boolean;
}

/** Para onde fica a areia, vista do mar. */
const TO_SAND_X = -0.64;
const TO_SAND_Y = 0.77;

/** A espuma sobe depressa e volta devagar. */
export function swash(time: number, along: number): number {
  const turn = time * 0.95 - along * 0.045;
  return 4.6 * Math.sin(turn + 0.55 * Math.sin(turn)) + 1.6 * Math.sin(time * 1.7 + along * 0.13);
}

export interface Flow { dx: number; dy: number }

/**
 * De onde vem a água de um ponto, em quadradinhos: perto da beira tudo vai e volta junto, e no fundo sobra só o balanço.
 * O desenho anda para o lado oposto. Quem chama muitas vezes passa o mesmo `out`, para não criar um objeto por ponto.
 */
export function flow(time: number, depth: number, along: number, reach = swash(time, along), out: Flow = { dx: 0, dy: 0 }): Flow {
  const pull = reach * (depth < 12 ? 1 : Math.exp((12 - depth) / 20));
  out.dx = -TO_SAND_X * pull;
  out.dy = -TO_SAND_Y * pull;
  if (depth > 0) {
    // A espuma anda inteira; quem ondula é a água aberta.
    const strength = Math.min(1, 0.25 + Math.max(0, depth - 14) / 24);
    const swell = 1.7 * strength * Math.sin(depth * 0.33 + time * 2.1 + 0.8 * Math.sin(along * 0.09));
    const sway = 1.3 * strength * Math.sin(along * 0.27 - time * 1.4 + depth * 0.12);
    out.dx += -TO_SAND_X * swell + 0.77 * sway;
    out.dy += -TO_SAND_Y * swell + 0.64 * sway;
  }
  return out;
}

const UNIFORMS = [
  "kinds", "water", "sand", "front", "size", "offset", "point", "time", "sandShift", "seaShift",
  "gone", "fadeTop", "alpha", "pointer", "wetColor", "shadeColor", "markColor",
] as const;

/** Uma praia já entregue à placa de vídeo. */
export interface Picture { textures: WebGLTexture[]; palette: Palette; offset: readonly [number, number] }

/** Pinta o mar num canvas do tamanho da tela. A placa de vídeo faz as contas, então a página continua leve. */
export class Sea {
  private readonly gl: WebGL2RenderingContext;
  private readonly at = {} as Record<(typeof UNIFORMS)[number], WebGLUniformLocation | null>;

  constructor(canvas: HTMLCanvasElement) {
    const gl = canvas.getContext("webgl2", { antialias: false, depth: false });
    if (!gl) throw new Error("webgl2 indisponível");
    this.gl = gl;
    const program = gl.createProgram();
    for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
      const shader = gl.createShader(type)!;
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
      const reasons = gl.getAttachedShaders(program)!.map((shader) => gl.getShaderInfoLog(shader));
      throw new Error(`a onda não compilou: ${reasons.join(" ")}`);
    }
    gl.useProgram(program);
    for (const name of UNIFORMS) this.at[name] = gl.getUniformLocation(program, name);
    ["kinds", "water", "sand", "front"].forEach((name, unit) => gl.uniform1i(gl.getUniformLocation(program, name), unit));
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  }

  load(world: World, palette: Palette): Picture {
    const { gl } = this;
    const { width, height } = world;
    const kinds = new Uint8Array(width * height * 4);
    const channel: Record<number, number> = { [FOAM]: 0, [SHADE]: 1, [WATER]: 2, [SAND]: 3 };
    world.kind.forEach((kind, i) => { if (kind in channel) kinds[i * 4 + channel[kind]] = 255; });
    const textures = [
      this.texture(gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, width, height, kinds),
      this.texture(gl.RGB8, gl.RGB, gl.UNSIGNED_BYTE, width, height, new Uint8Array(world.rgb.buffer)),
      this.texture(gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, width, height, new Uint8Array(world.sand.buffer)),
      this.texture(gl.R32F, gl.RED, gl.FLOAT, 1, height, world.front, gl.NEAREST),
    ];
    return { textures, palette, offset: world.offset };
  }

  drop(picture: Picture): void {
    for (const texture of picture.textures) this.gl.deleteTexture(texture);
  }

  private texture(inside: number, format: number, type: number, width: number, height: number, data: ArrayBufferView, filter: number = this.gl.LINEAR): WebGLTexture {
    const { gl } = this;
    const texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texImage2D(gl.TEXTURE_2D, 0, inside, width, height, 0, format, type, data);
    for (const wrap of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, wrap, gl.CLAMP_TO_EDGE);
    for (const side of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, side, filter);
    return texture;
  }

  /** Pinta um quadro. `cell` é quantos pontos do canvas vale um quadradinho da arte. */
  draw(moment: Moment, cell: number, picture: Picture, old: Picture | null = null, amount = 0): void {
    const { gl, at } = this;
    const { width, height } = gl.canvas;
    gl.viewport(0, 0, width, height);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.uniform2f(at.size, width / cell, height / cell);
    gl.uniform1f(at.point, 1 / cell);
    gl.uniform1f(at.time, moment.time);
    gl.uniform1f(at.sandShift, moment.sandShift);
    gl.uniform1f(at.seaShift, moment.seaShift);
    gl.uniform1f(at.gone, moment.gone);
    gl.uniform1f(at.fadeTop, moment.fadeTop ? 1 : 0);
    gl.uniform3f(at.pointer, moment.pointer.x, moment.pointer.y, moment.pointer.force);
    this.paint(picture, 1);
    // Enquanto o modo muda, as cores de antes ficam por cima e vão sumindo.
    if (old) this.paint(old, amount);
  }

  private paint({ textures, palette, offset }: Picture, alpha: number): void {
    const { gl, at } = this;
    textures.forEach((texture, unit) => {
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, texture);
    });
    for (const [name, tone] of [["wetColor", palette.wet], ["shadeColor", palette.shade], ["markColor", palette.mark]] as const) {
      gl.uniform3fv(at[name], tone.map((value) => value / 255));
    }
    gl.uniform2f(at.offset, ...offset);
    gl.uniform1f(at.alpha, alpha);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
}
