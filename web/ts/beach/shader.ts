/** A onda pintada ponto por ponto pela placa de vídeo. A arte diz o que há em cada lugar, e aqui os contornos viram curvas. */
export const VERTEX = `#version 300 es
void main() {
  vec2 corner = vec2(gl_VertexID & 1, gl_VertexID >> 1);
  gl_Position = vec4(corner * 4.0 - 1.0, 0.0, 1.0);
}`;

/** As contas de `swash` e `flow` são as mesmas de sea.ts, que a Hermes usa para acompanhar a água. */
export const FRAGMENT = `#version 300 es
precision highp float;
uniform sampler2D kinds;   // quanto há de espuma, sombra, água e areia seca
uniform sampler2D water;   // cor da água, também debaixo da espuma
uniform sampler2D sand;    // cor da areia, também debaixo da água, e onde ela tem uma marca
uniform sampler2D front;   // coluna da beira em cada linha
uniform vec2 size;         // tamanho da cena, em quadradinhos da arte
uniform vec2 offset;       // onde a arte começa
uniform float point;       // quantos quadradinhos vale um ponto da tela
uniform float time;
uniform float sandShift;
uniform float seaShift;
uniform float gone;
uniform float fadeTop;
uniform float alpha;
uniform vec3 pointer;
uniform vec3 wetColor;
uniform vec3 shadeColor;
uniform vec3 markColor;
out vec4 color;

const float MARGIN = 16.0;
const vec2 TO_SAND = vec2(-0.64, 0.77);

float hash(vec2 p) {
  vec3 q = fract(vec3(p.xyx) * 0.1031);
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
/** Lê a textura com uma curva suave entre um quadradinho e outro, em vez de degraus. */
vec4 smoothRead(sampler2D image, vec2 p) {
  vec2 total = vec2(textureSize(image, 0));
  p -= 0.5;
  vec2 f = fract(p), i = p - f;
  vec2 w0 = (1.0 - f) * (1.0 - f) * (1.0 - f) / 6.0;
  vec2 w1 = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
  vec2 w3 = f * f * f / 6.0;
  vec2 w2 = 1.0 - w0 - w1 - w3;
  vec2 low = w0 + w1, high = w2 + w3;
  vec2 a = (i - 0.5 + w1 / low) / total, b = (i + 1.5 + w3 / high) / total;
  return (texture(image, a) * low.x + texture(image, vec2(b.x, a.y)) * high.x) * low.y
       + (texture(image, vec2(a.x, b.y)) * low.x + texture(image, b) * high.x) * high.y;
}
float frontAt(float y) {
  y = clamp(y - 0.5, 0.0, float(textureSize(front, 0).y) - 1.001);
  int row = int(y);
  return mix(texelFetch(front, ivec2(0, row), 0).r, texelFetch(front, ivec2(0, row + 1), 0).r, fract(y));
}
float swash(float t, float along) {
  float turn = t * 0.95 - along * 0.045;
  return 4.6 * sin(turn + 0.55 * sin(turn)) + 1.6 * sin(t * 1.7 + along * 0.13);
}
vec2 flow(float t, float depth, float along) {
  vec2 move = -TO_SAND * swash(t, along) * (depth < 12.0 ? 1.0 : exp((12.0 - depth) / 20.0));
  if (depth > 0.0) {
    float strength = min(1.0, 0.25 + max(0.0, depth - 14.0) / 24.0);
    float swell = 1.7 * strength * sin(depth * 0.33 + t * 2.1 + 0.8 * sin(along * 0.09));
    float sway = 1.3 * strength * sin(along * 0.27 - t * 1.4 + depth * 0.12);
    move += -TO_SAND * swell + vec2(0.77, 0.64) * sway;
  }
  return move;
}
/** A cor em volta de um ponto, sem os detalhes dele. */
vec3 around(sampler2D image, vec2 p, float reach) {
  vec2 total = vec2(textureSize(image, 0));
  return (texture(image, (p + vec2(reach, 0)) / total).rgb + texture(image, (p - vec2(reach, 0)) / total).rgb
        + texture(image, (p + vec2(0, reach)) / total).rgb + texture(image, (p - vec2(0, reach)) / total).rgb) / 4.0;
}
/** Um contorno nítido, com só um ponto de transição para não serrilhar. */
float edge(float value) { return smoothstep(-point, point, value); }

void main() {
  vec2 p = vec2(gl_FragCoord.x, size.y / point - gl_FragCoord.y) * point;
  float kept = min((size.y - p.y) / (9.0 + gone * 42.0), fadeTop > 0.5 ? p.y / 7.0 : 1.0);
  kept = smoothstep(0.0, 1.0, kept) * alpha;

  vec2 ground = p + MARGIN - vec2(0, sandShift);
  vec2 here = p + MARGIN - vec2(0, seaShift);
  ground.y = max(ground.y, 0.5);
  here.y = max(here.y, 0.5);
  vec4 dry = smoothRead(sand, ground);
  vec3 paint = mix(dry.rgb, markColor, edge(dry.a - 0.36));
  float depth = (here.x - frontAt(here.y)) * 0.64;
  if (depth < -22.0) { color = vec4(paint * kept, kept); return; }

  vec2 art = here - MARGIN - offset;
  float along = art.x * 0.77 + art.y * 0.64;
  vec2 total = vec2(textureSize(kinds, 0));
  vec2 from = here + flow(time, depth, along);
  vec2 apart = p - pointer.xy;
  float away = length(apart);
  if (pointer.z > 0.02 && away < 22.0 && away > 0.01) {
    from += apart / away * 2.6 * pointer.z * (1.0 - away / 22.0) * sin(away * 0.75 - time * 9.0);
  }
  // Um tremor pequeno, preso ao desenho, para a curva parecer água e não um arredondado de régua.
  vec2 rough = vec2(noise(from * 0.9), noise(from * 0.9 + 40.0)) - 0.5;
  rough += 0.5 * (vec2(noise(from * 2.3 + 9.0), noise(from * 2.3 + 70.0)) - 0.5);
  vec4 kind = smoothRead(kinds, from + rough * 1.1);

  // A areia lembra por onde a água passou há pouco, e vai secando.
  float wet = 0.0;
  for (int k = 0; k < 6; k++) {
    float ago = float(k) * 0.45;
    vec2 then = here + flow(time - ago, depth, along);
    float covered = 1.0 - texture(kinds, then / total).a;
    wet = max(wet, smoothstep(0.25, 0.75, covered) * (1.0 - ago / 2.7));
  }
  paint = mix(paint, wetColor, wet);

  float foam = kind.r + kind.g;
  float bare = 1.0 - foam - kind.b;
  // A espuma faz uma sombra fina na areia, que destaca o contorno.
  vec4 above = smoothRead(kinds, from + rough * 1.1 + vec2(-0.35, -0.75));
  paint *= 1.0 - 0.22 * edge(above.r + above.g + 0.16 - max(above.b, 1.0 - above.r - above.g - above.b));

  // Reforça as faixas da água e risca as ondinhas de longe.
  vec3 sea = smoothRead(water, from + rough * 1.5).rgb;
  sea += (sea - around(water, from, 2.2)) * 0.8;
  vec2 lie = vec2(from.x * 0.93 + from.y * 0.37, from.y * 0.93 - from.x * 0.37);
  float ripple = noise(lie * vec2(0.11, 0.42) + vec2(time * 0.12, 0)) + 0.35 * noise(lie * vec2(0.4, 1.3));
  float open = smoothstep(10.0, 26.0, depth);
  sea *= 1.0 + open * (0.13 * edge((0.05 - abs(ripple - 0.86)) * 4.0) - 0.12 * edge((0.08 - abs(ripple - 0.5)) * 4.0));
  float light = sin(depth * 0.24 + time * 1.5 + 1.4 * sin(along * 0.06)) + (noise(from * vec2(0.35, 0.8)) - 0.5) * 0.9;
  sea *= 1.0 + 0.05 * edge((light - 0.75) * 3.0) - 0.07 * edge((-0.75 - light) * 3.0);
  paint = mix(paint, sea, edge(kind.b + foam - bare));

  float inFoam = foam + 0.14 - max(kind.b, bare);
  vec3 white = mix(vec3(1.0), shadeColor, edge(kind.g - kind.r + (noise(from * 0.7 + time * 0.25) - 0.5) * 0.35));
  paint = mix(paint, white, edge(inFoam));

  // Brilhos na água funda: estrelas de quatro pontas que acendem e apagam.
  if (depth > 14.0 && kind.b > 0.9) {
    vec2 tile = floor(here / 11.0);
    float luck = hash(tile);
    float age = mod(time + luck * 9.0, 3.0 + luck * 5.0);
    if (age < 0.6) {
      vec2 star = abs(here - (tile + 0.25 + 0.5 * vec2(hash(tile + 3.0), hash(tile + 8.0))) * 11.0);
      float glow = sin(age / 0.6 * 3.1416);
      paint = mix(paint, vec3(1.0), glow * edge(1.5 * glow - sqrt(star.x * 1.6) - sqrt(star.y * 1.6) + 0.35));
    }
  }
  color = vec4(paint * kept, kept);
}`;
