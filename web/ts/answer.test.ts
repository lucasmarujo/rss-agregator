import assert from "node:assert/strict";
import { test } from "node:test";
import { readAnswer, Refused } from "./answer.ts";

test("devolve os dados quando o site aceita", async () => {
  assert.deepEqual(await readAnswer(Response.json({ name: "Blog" })), { name: "Blog" });
  assert.equal(await readAnswer(new Response(null, { status: 204 })), undefined);
});

test("mostra a mensagem do site quando ele recusa", async () => {
  const refused = Response.json({ message: "Você já segue esta fonte." }, { status: 422 });
  await assert.rejects(readAnswer(refused), new Refused("Você já segue esta fonte."));
});

test("explica o erro que vem sem mensagem", async () => {
  await assert.rejects(readAnswer(new Response("Bad Gateway", { status: 502 })), /Recarregue a página/);
});
