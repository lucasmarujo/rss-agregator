import assert from "node:assert/strict";
import { test } from "node:test";
import { languageOf, matches, splitKeywords } from "./text.ts";

test("a busca ignora acentos, maiúsculas e a ordem das palavras", () => {
  const news = "Negócios Google finalmente admite que seus resumos derrubam audiência de sites";
  for (const query of ["", "  ", "negocios", "AUDIÊNCIA", "sites google", " goo  adm "]) assert.ok(matches(news, query), query);
  for (const query of ["gemini", "google gemini"]) assert.ok(!matches(news, query), query);
});

test("separa as palavras do tema por vírgulas", () => {
  assert.deepEqual(splitKeywords(" robô,, tool   use , Robo, ROS,"), ["robô", "tool use", "ROS"]);
  assert.deepEqual(splitKeywords(" , "), []);
});

test("descobre o idioma da notícia pelo texto", () => {
  for (const text of [
    "OpenAI lança novo modelo para empresas",
    "O que muda com a nova lei de IA no Brasil",
    "Claude ganha memória e fica mais rápido",
  ]) assert.equal(languageOf(text), "pt", text);
  for (const text of [
    "Google’s Gemini AI code breach is being investigated by the FBI",
    "How LLMs work, an intuitive and visual guide",
    "Gemini 4 launches",
    "A café owner built an agent",
  ]) assert.equal(languageOf(text), "en", text);
});
