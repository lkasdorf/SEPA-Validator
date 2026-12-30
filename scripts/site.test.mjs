// Tests for the website generator (site-lib.mjs): the articles are complete in
// both languages and the built site has no dead internal links.
// Run: node --test scripts/*.test.mjs
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import {
  BASE_URL,
  LANGS,
  articlePath,
  buildSite,
  checkArticles,
  loadArticles,
  parseArticle,
  renderArticle,
} from "./site-lib.mjs";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const articles = loadArticles(path.join(repoRoot, "site", "articles"));

const article = (over = {}) => ({
  id: "a", lang: "en", slug: "a-page", title: "T", description: "D", heading: "H", summary: "S", order: 1, body: "<p>x</p>",
  ...over,
});

function filesBelow(dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const full = path.join(dir, e.name);
    return e.isDirectory() ? filesBelow(full) : [full];
  });
}

test("parseArticle reads the header and the body", () => {
  const a = parseArticle('<!--\n{"id":"a","lang":"de","slug":"eine-seite","title":"T","description":"D","heading":"H","summary":"S","order":2}\n-->\n<p>Text</p>\n');
  assert.equal(a.slug, "eine-seite");
  assert.equal(a.body, "<p>Text</p>");
});

test("parseArticle rejects a missing header, a missing key and a bad slug", () => {
  assert.throws(() => parseArticle("<p>Text</p>", "x.html"), /x\.html: missing the JSON header/);
  assert.throws(() => parseArticle('<!--{"id":"a"}--><p>x</p>'), /header has no "lang"/);
  const header = (slug) => `<!--{"id":"a","lang":"en","slug":"${slug}","title":"T","description":"D","heading":"H","summary":"S","order":1}-->`;
  assert.throws(() => parseArticle(header("Bad Slug")), /not lowercase-with-hyphens/);
});

test("checkArticles wants every article in every language, with the same order", () => {
  assert.throws(() => checkArticles([article()]), /has no de version/);
  assert.throws(() => checkArticles([article(), article({ lang: "de", order: 2 })]), /different "order"/);
  assert.throws(() => checkArticles([article(), article({ id: "b" }), article({ lang: "de" }), article({ id: "b", lang: "de" })]), /duplicate en:slug/);
  checkArticles([article(), article({ lang: "de" })]);
});

test("an article page links its other language and names itself as canonical", () => {
  const en = articles.find((a) => a.lang === "en");
  const de = articles.find((a) => a.lang === "de" && a.id === en.id);
  const html = renderArticle(en, articles);
  assert.ok(html.includes(`<link rel="canonical" href="${BASE_URL}${articlePath(en)}">`));
  assert.ok(html.includes(`<link rel="alternate" hreflang="de" href="${BASE_URL}${articlePath(de)}">`));
  assert.ok(html.includes(`<html lang="en">`));
  assert.ok(!html.includes("undefined"));
});

test("the built site has every page, no dead internal link and a complete sitemap", () => {
  const out = fs.mkdtempSync(path.join(os.tmpdir(), "site-"));
  const pages = buildSite(repoRoot, out);
  assert.equal(pages.length, 4 + articles.length);

  const files = filesBelow(out);
  // The PII guard rejects .xml anywhere in the repo; the build must not need one either.
  assert.deepEqual(files.filter((f) => /\.(xml|xsd)$/i.test(f)), []);
  assert.ok(!fs.existsSync(path.join(out, "articles")), "article sources are not published");

  for (const page of pages) {
    const file = path.join(out, page, "index.html");
    assert.ok(fs.existsSync(file), `${page} is written`);
    const html = fs.readFileSync(file, "utf8");
    for (const [, target] of html.matchAll(/\s(?:href|src)="([^"]+)"/g)) {
      if (/^(https?:|#|mailto:)/.test(target)) continue;
      const [rel, anchor] = target.split("#");
      let resolved = path.join(out, page, rel);
      if (fs.existsSync(resolved) && fs.statSync(resolved).isDirectory()) resolved = path.join(resolved, "index.html");
      assert.ok(fs.existsSync(resolved), `${page}: link ${target} leads nowhere`);
      if (anchor) {
        assert.ok(fs.readFileSync(resolved, "utf8").includes(`id="${anchor}"`), `${page}: ${target} has no such anchor`);
      }
    }
  }

  const sitemap = fs.readFileSync(path.join(out, "sitemap.txt"), "utf8").trim().split("\n");
  assert.deepEqual(sitemap, pages.map((p) => BASE_URL + p));
  assert.equal(new Set(sitemap).size, sitemap.length);
});

test("the hand-written start pages link every article of their language", () => {
  for (const lang of Object.keys(LANGS)) {
    const html = fs.readFileSync(path.join(repoRoot, "site", LANGS[lang].home, "index.html"), "utf8");
    for (const a of articles.filter((a) => a.lang === lang)) {
      const href = articlePath(a).slice(LANGS[lang].home.length);
      assert.ok(html.includes(`href="${href}"`), `${lang} start page does not link ${href}`);
    }
  }
});

test("the articles contain no en or em dashes", () => {
  for (const a of articles) {
    assert.ok(!/[\u2013\u2014]/.test(a.body + a.title + a.description), `${a.lang}/${a.slug} contains an en or em dash`);
  }
});
