import assert from "node:assert/strict";
import { test } from "node:test";
import { matches, splitKeywords } from "./text.ts";

test("a busca ignora acentos, maiúsculas e a ordem das palavras", () => {
  const news = "Negócios Google finalmente admite que seus resumos derrubam audiência de sites";
  for (const query of ["", "  ", "negocios", "AUDIÊNCIA", "sites google", " goo  adm "]) assert.ok(matches(news, query), query);
  for (const query of ["gemini", "google gemini"]) assert.ok(!matches(news, query), query);
});

test("separa as palavras do tema por vírgulas", () => {
  assert.deepEqual(splitKeywords(" robô,, tool   use , Robo, ROS,"), ["robô", "tool use", "ROS"]);
  assert.deepEqual(splitKeywords(" , "), []);
});
