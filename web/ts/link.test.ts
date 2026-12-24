import assert from "node:assert/strict";
import { test } from "node:test";
import { readLink } from "./link.ts";

test("entende o que a pessoa cola no campo", () => {
  const channel = { address: "youtube.com/@lucas.marujo", kind: "Canal do YouTube", name: "lucas.marujo" };
  for (const text of ["@lucas.marujo", "youtube.com/@lucas.marujo", " https://www.youtube.com/@lucas.marujo/videos?view=0 "]) {
    assert.deepEqual(readLink(text), channel, text);
  }
  assert.equal(readLink("https://m.youtube.com/channel/UCabc")?.address, "youtube.com/channel/UCabc");
  assert.deepEqual(readLink("https://github.com/lucasmarujo/rss-agregator/issues"),
    { address: "github.com/lucasmarujo/rss-agregator", kind: "GitHub", name: "lucasmarujo/rss-agregator" });
  assert.deepEqual(readLink("tecnoblog.net/feed/"), { address: "tecnoblog.net/feed", kind: "RSS", name: "tecnoblog.net" });
});

test("guarda a parte do endereço que escolhe o feed", () => {
  assert.equal(readLink("https://blog.com/?feed=rss2")?.address, "blog.com?feed=rss2");
});

test("recusa o que não é uma fonte", () => {
  for (const text of ["", "   ", "oi", "duas palavras", "javascript:alert(1)", "ftp://site.com", "http://", "@", "localhost",
    "youtube.com", "youtube.com/watch?v=abc", "youtu.be/abc", "youtube.com/@%E0", "github.com/lucasmarujo"]) {
    assert.equal(readLink(text), null, text);
  }
});
