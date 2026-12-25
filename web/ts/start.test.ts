import assert from "node:assert/strict";
import { test } from "node:test";

let turn = 0;

/** Abre a página num navegador de mentira, com os cookies dados e o computador no claro ou no escuro. */
async function open(cookies: string, darkComputer = false) {
  const root = { dataset: {} as Record<string, string>, classList: { add() {} } };
  let saved = cookies;
  const page = {
    documentElement: root,
    get cookie() { return saved; },
    set cookie(value: string) { saved = value.split("; ")[0]; },
  };
  Object.assign(globalThis, { document: page, window: globalThis, addEventListener() {}, matchMedia: () => ({ matches: darkComputer }) });
  await import(`./start.ts?${++turn}`);
  return { root, cookies: () => saved };
}

test("sem escolha, começa com o modo do computador", async () => {
  assert.equal((await open("")).root.dataset.mode, "light");
  assert.equal((await open("", true)).root.dataset.mode, "dark");
});

test("a escolha salva vale antes de a página aparecer", async () => {
  assert.equal((await open("outro=1; mode=light", true)).root.dataset.mode, "light");
  assert.equal((await open("mode=dark")).root.dataset.mode, "dark");
});

test("valor desconhecido no cookie cai no padrão", async () => {
  for (const cookie of ["mode=roxo", "mode=", "darkmode=dark", "mode=system"]) {
    assert.equal((await open(cookie)).root.dataset.mode, "light", cookie);
    assert.equal((await open(cookie, true)).root.dataset.mode, "dark", cookie);
  }
});

test("cada escolha tem o seu padrão e o seu cookie", async () => {
  const first = (await open("")).root.dataset;
  assert.equal(first.style, "orla");
  assert.deepEqual([first.images, first.newtab], ["on", "on"]);
  const later = (await open("style=jornal; images=off; mode=dark; newtab=talvez")).root.dataset;
  assert.equal(later.style, "jornal");
  assert.deepEqual([later.images, later.mode, later.newtab], ["off", "dark", "on"]);
});

test("escolher muda a página e fica salvo", async () => {
  const { root, cookies } = await open("");
  prefs.save("mode", "dark");
  assert.equal(root.dataset.mode, "dark");
  assert.equal(cookies(), "mode=dark");
  assert.equal(prefs.get("mode"), "dark");
});
