// Builds the project website (GitHub Pages) from site/: the two hand-written
// start pages are copied as they are, the help articles in site/articles/ are
// wrapped in a shared layout, and the overview pages and the sitemap are generated.
// No dependencies. Used by build-site.mjs and site.test.mjs.
import fs from "node:fs";
import path from "node:path";

export const BASE_URL = "https://lkasdorf.github.io/SEPA-Validator/";
const REPO = "https://github.com/lkasdorf/SEPA-Validator";

/** Texts of the shared layout, per language. `help` is the folder of the articles. */
export const LANGS = {
  en: {
    home: "",
    help: "help/",
    locale: "en_US",
    skip: "Skip to content",
    nav: { checks: ["#checks", "Checks"], formats: ["#formats", "Formats"], install: ["#install", "Install"], help: "Help", other: "Deutsch" },
    helpTitle: "SEPA file rejected? Typical errors and how to find them",
    helpDescription:
      "Typical errors in SEPA XML files (pain.001, pain.008) that the XSD schema does not catch: what the message means and how to fix the file.",
    helpHeading: "SEPA file rejected? Typical errors and how to fix them",
    helpIntro:
      "A SEPA file can be valid against the XSD schema and still fail at the bank. Each page explains one error with an example and shows how to correct the file. SEPA Validator reports all of them with the line number.",
    breadcrumbHome: "SEPA Validator",
    breadcrumbHelp: "Help",
    more: "More errors in SEPA files",
    ctaHeading: "Check the file before you upload it",
    ctaText:
      "SEPA Validator is a free, open-source Windows app. It reports errors like these with the line number and checks files locally, without uploading them.",
    ctaButton: "Download for Windows",
    ctaMore: "What the app checks",
    footer: {
      changelog: "Changelog",
      license:
        'SEPA Validator is open source under the <a href="' + REPO + '/blob/master/LICENSE">MIT license</a>. It is an independent project and not affiliated with the European Payments Council, the Deutsche Kreditwirtschaft or any bank.',
      disclaimer:
        "The pages describe what the app checks and where the rules come from. They are not legal or banking advice; what a bank accepts is decided by its own checks.",
      hosting:
        'This page sets no cookies and loads nothing from third parties. It is hosted on GitHub Pages; GitHub processes technical access data such as the IP address (<a href="https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement">GitHub privacy statement</a>).',
    },
  },
  de: {
    home: "de/",
    help: "de/hilfe/",
    locale: "de_DE",
    skip: "Zum Inhalt springen",
    nav: { checks: ["#pruefungen", "Prüfungen"], formats: ["#formate", "Formate"], install: ["#installation", "Installation"], help: "Hilfe", other: "English" },
    helpTitle: "SEPA-Datei abgelehnt? Typische Fehler und wie man sie findet",
    helpDescription:
      "Typische Fehler in SEPA-XML-Dateien (pain.001, pain.008), die das XSD-Schema nicht erkennt: was die Meldung bedeutet und wie sich die Datei korrigieren lässt.",
    helpHeading: "SEPA-Datei abgelehnt? Typische Fehler und ihre Korrektur",
    helpIntro:
      "Eine SEPA-Datei kann dem XSD-Schema entsprechen und trotzdem bei der Bank scheitern. Jede Seite erklärt einen Fehler an einem Beispiel und zeigt, wie sich die Datei korrigieren lässt. SEPA Validator meldet alle mit Zeilennummer.",
    breadcrumbHome: "SEPA Validator",
    breadcrumbHelp: "Hilfe",
    more: "Weitere Fehler in SEPA-Dateien",
    ctaHeading: "Die Datei vor dem Einreichen prüfen",
    ctaText:
      "SEPA Validator ist eine kostenlose Windows-App (Open Source). Sie meldet solche Fehler mit Zeilennummer und prüft die Dateien lokal, ohne sie hochzuladen.",
    ctaButton: "Download für Windows",
    ctaMore: "Was die App prüft",
    footer: {
      changelog: "Änderungen",
      license:
        'SEPA Validator ist Open Source unter der <a href="' + REPO + '/blob/master/LICENSE">MIT-Lizenz</a>. Das Projekt ist unabhängig und steht in keiner Verbindung zum European Payments Council, zur Deutschen Kreditwirtschaft oder zu einer Bank.',
      disclaimer:
        "Die Seiten beschreiben, was die App prüft und woher die Regeln stammen. Sie sind keine Rechts- oder Bankberatung; was eine Bank annimmt, entscheidet ihre eigene Prüfung.",
      hosting:
        'Diese Seite setzt keine Cookies und lädt nichts von Dritten. Sie liegt bei GitHub Pages; GitHub verarbeitet dabei technische Zugriffsdaten wie die IP-Adresse (<a href="https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement">Datenschutzerklärung von GitHub, englisch</a>).',
    },
  },
};

const META_KEYS = ["id", "lang", "slug", "title", "description", "heading", "summary", "order"];

export function escapeHtml(text) {
  return String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}

/**
 * An article file is a JSON object in an HTML comment, followed by the body:
 * <!--\n{ "id": …, "lang": …, … }\n-->\n<p>…</p>
 */
export function parseArticle(source, name = "article") {
  const match = /^<!--\s*(\{[\s\S]*?\})\s*-->\s*/.exec(source);
  if (!match) throw new Error(`${name}: missing the JSON header comment`);
  let meta;
  try {
    meta = JSON.parse(match[1]);
  } catch (e) {
    throw new Error(`${name}: header is not valid JSON (${e.message})`);
  }
  for (const key of META_KEYS) {
    if (meta[key] === undefined || meta[key] === "") throw new Error(`${name}: header has no "${key}"`);
  }
  if (!LANGS[meta.lang]) throw new Error(`${name}: unknown language "${meta.lang}"`);
  if (!/^[a-z0-9]+(-[a-z0-9]+)*$/.test(meta.slug)) throw new Error(`${name}: slug "${meta.slug}" is not lowercase-with-hyphens`);
  return { ...meta, body: source.slice(match[0].length).trim() };
}

/** All articles of site/articles/, sorted by `order`. Every id must exist in every language. */
export function loadArticles(dir) {
  const articles = fs
    .readdirSync(dir)
    .filter((f) => f.endsWith(".html"))
    .sort()
    .map((f) => parseArticle(fs.readFileSync(path.join(dir, f), "utf8"), f));
  checkArticles(articles);
  return articles.sort((a, b) => a.order - b.order || a.id.localeCompare(b.id));
}

export function checkArticles(articles) {
  const langs = Object.keys(LANGS);
  const seen = new Set();
  for (const a of articles) {
    for (const key of [`${a.lang}:id:${a.id}`, `${a.lang}:slug:${a.slug}`]) {
      if (seen.has(key)) throw new Error(`duplicate ${key}`);
      seen.add(key);
    }
  }
  for (const id of new Set(articles.map((a) => a.id))) {
    const versions = articles.filter((a) => a.id === id);
    for (const lang of langs) {
      if (!versions.some((a) => a.lang === lang)) throw new Error(`article "${id}" has no ${lang} version`);
    }
    if (new Set(versions.map((a) => a.order)).size !== 1) throw new Error(`article "${id}" has different "order" values`);
  }
}

/** Path of an article inside the site, e.g. "de/hilfe/iban-pruefziffer/". */
export function articlePath(article) {
  return `${LANGS[article.lang].help}${article.slug}/`;
}

/** "../" for every folder of `pagePath`, so links work under any base path. */
function up(pagePath) {
  return "../".repeat(pagePath.split("/").filter(Boolean).length);
}

function head({ lang, title, description, pagePath, alternates, root, jsonLd }) {
  const t = LANGS[lang];
  const other = lang === "en" ? "de" : "en";
  const image = `${BASE_URL}assets/${lang === "de" ? "social-preview-de.png" : "social-preview.png"}`;
  return `<!doctype html>
<html lang="${lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${escapeHtml(title)}</title>
<meta name="description" content="${escapeHtml(description)}">
<link rel="canonical" href="${BASE_URL}${pagePath}">
<link rel="alternate" hreflang="en" href="${BASE_URL}${alternates.en}">
<link rel="alternate" hreflang="de" href="${BASE_URL}${alternates.de}">
<link rel="alternate" hreflang="x-default" href="${BASE_URL}${alternates.en}">
<meta property="og:type" content="article">
<meta property="og:site_name" content="SEPA Validator">
<meta property="og:locale" content="${t.locale}">
<meta property="og:locale:alternate" content="${LANGS[other].locale}">
<meta property="og:url" content="${BASE_URL}${pagePath}">
<meta property="og:title" content="${escapeHtml(title)}">
<meta property="og:description" content="${escapeHtml(description)}">
<meta property="og:image" content="${image}">
<meta property="og:image:width" content="1280">
<meta property="og:image:height" content="640">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" type="image/png" href="${root}assets/icon.png">
<link rel="stylesheet" href="${root}assets/style.css">
<script type="application/ld+json">
${JSON.stringify(jsonLd, null, 2)}
</script>
</head>
<body>
<a class="skip" href="#main">${t.skip}</a>`;
}

function header(lang, root, otherPath) {
  const t = LANGS[lang];
  const other = lang === "en" ? "de" : "en";
  const home = root + t.home;
  const section = ([anchor, label]) => `<a href="${home}${anchor}">${label}</a>`;
  return `<header class="top">
  <div class="wrap">
    <a class="brand" href="${home}"><img src="${root}assets/icon.png" alt="" width="30" height="30">SEPA Validator</a>
    <nav aria-label="${lang === "de" ? "Seite" : "Page"}">
      ${section(t.nav.checks)}
      ${section(t.nav.formats)}
      ${section(t.nav.install)}
      <a href="${root}${t.help}">${t.nav.help}</a>
      <a href="${REPO}">GitHub</a>
      <a class="lang" href="${root}${otherPath}" hreflang="${other}" lang="${other}">${t.nav.other}</a>
    </nav>
  </div>
</header>`;
}

function footer(lang, root, otherPath) {
  const t = LANGS[lang];
  const other = lang === "en" ? "de" : "en";
  return `<footer>
  <div class="wrap">
    <nav aria-label="${lang === "de" ? "Projekt" : "Project"}">
      <a href="${REPO}">GitHub</a>
      <a href="${REPO}/releases">Releases</a>
      <a href="${REPO}/blob/master/CHANGELOG.md">${t.footer.changelog}</a>
      <a href="${REPO}/issues">Issues</a>
      <a href="${root}${otherPath}" hreflang="${other}" lang="${other}">${t.nav.other}</a>
    </nav>
    <p>${t.footer.license}</p>
    <p>${t.footer.disclaimer}</p>
    <p>${t.footer.hosting}</p>
  </div>
</footer>
</body>
</html>
`;
}

function topicList(articles, root) {
  const items = articles
    .map((a) => `      <li><a href="${root}${articlePath(a)}">${escapeHtml(a.heading)}</a><span>${escapeHtml(a.summary)}</span></li>`)
    .join("\n");
  return `<ul class="topics">\n${items}\n    </ul>`;
}

/** The page of one article. `articles` are all articles, to link the other language and the related pages. */
export function renderArticle(article, articles) {
  const { lang } = article;
  const t = LANGS[lang];
  const pagePath = articlePath(article);
  const root = up(pagePath);
  const alternates = Object.fromEntries(articles.filter((a) => a.id === article.id).map((a) => [a.lang, articlePath(a)]));
  const otherPath = alternates[lang === "en" ? "de" : "en"];
  const related = articles.filter((a) => a.lang === lang && a.id !== article.id);
  const jsonLd = {
    "@context": "https://schema.org",
    "@type": "TechArticle",
    headline: article.heading,
    description: article.description,
    inLanguage: lang,
    url: BASE_URL + pagePath,
    mainEntityOfPage: BASE_URL + pagePath,
    author: { "@type": "Person", name: "Leon Kasdorf", url: "https://github.com/lkasdorf" },
    about: { "@type": "SoftwareApplication", name: "SEPA Validator", url: BASE_URL + t.home },
  };
  return `${head({ lang, title: article.title, description: article.description, pagePath, alternates, root, jsonLd })}
${header(lang, root, otherPath)}

<main id="main">
<article class="wrap article">
  <nav class="crumbs" aria-label="Breadcrumb"><a href="${root}${t.home}">${t.breadcrumbHome}</a> / <a href="${root}${t.help}">${t.breadcrumbHelp}</a></nav>
  <h1>${escapeHtml(article.heading)}</h1>
${article.body}

  <aside class="cta">
    <h2>${t.ctaHeading}</h2>
    <p>${t.ctaText}</p>
    <div class="actions">
      <a class="btn primary" href="${REPO}/releases/latest">${t.ctaButton}</a>
      <a class="btn" href="${root}${t.home}${t.nav.checks[0]}">${t.ctaMore}</a>
    </div>
  </aside>
</article>

<section>
  <div class="wrap">
    <h2>${t.more}</h2>
    ${topicList(related, root)}
  </div>
</section>
</main>

${footer(lang, root, otherPath)}`;
}

/** The overview page of one language. */
export function renderIndex(lang, articles) {
  const t = LANGS[lang];
  const pagePath = t.help;
  const root = up(pagePath);
  const alternates = { en: LANGS.en.help, de: LANGS.de.help };
  const otherPath = alternates[lang === "en" ? "de" : "en"];
  const own = articles.filter((a) => a.lang === lang);
  const jsonLd = {
    "@context": "https://schema.org",
    "@type": "CollectionPage",
    name: t.helpHeading,
    description: t.helpDescription,
    inLanguage: lang,
    url: BASE_URL + pagePath,
    hasPart: own.map((a) => ({ "@type": "TechArticle", headline: a.heading, url: BASE_URL + articlePath(a) })),
  };
  return `${head({ lang, title: t.helpTitle, description: t.helpDescription, pagePath, alternates, root, jsonLd })}
${header(lang, root, otherPath)}

<main id="main">
<div class="wrap article">
  <nav class="crumbs" aria-label="Breadcrumb"><a href="${root}${t.home}">${t.breadcrumbHome}</a></nav>
  <h1>${escapeHtml(t.helpHeading)}</h1>
  <p class="lead">${t.helpIntro}</p>
  ${topicList(own, root)}

  <aside class="cta">
    <h2>${t.ctaHeading}</h2>
    <p>${t.ctaText}</p>
    <div class="actions">
      <a class="btn primary" href="${REPO}/releases/latest">${t.ctaButton}</a>
      <a class="btn" href="${root}${t.home}${t.nav.checks[0]}">${t.ctaMore}</a>
    </div>
  </aside>
</div>
</main>

${footer(lang, root, otherPath)}`;
}

/** Every page of the site as a path below the base URL, start pages first. */
export function pagePaths(articles) {
  const langs = Object.keys(LANGS);
  return [
    ...langs.map((l) => LANGS[l].home),
    ...langs.map((l) => LANGS[l].help),
    ...articles.map(articlePath),
  ];
}

export function renderSitemap(articles) {
  return pagePaths(articles).map((p) => BASE_URL + p).join("\n") + "\n";
}

/**
 * Writes the whole site to `outDir`: site/ without the article sources, the
 * README screenshots and the app icon (kept only once in the repo), the article
 * and overview pages and sitemap.txt. Returns the pages written.
 */
export function buildSite(repoRoot, outDir) {
  const site = path.join(repoRoot, "site");
  const articles = loadArticles(path.join(site, "articles"));
  fs.mkdirSync(outDir, { recursive: true });
  fs.cpSync(site, outDir, {
    recursive: true,
    filter: (src) => path.relative(site, src).split(path.sep)[0] !== "articles",
  });
  const assets = path.join(outDir, "assets");
  for (const shot of ["screenshot.png", "screenshot-de.png", "screenshot-statement.png"]) {
    fs.copyFileSync(path.join(repoRoot, "docs", shot), path.join(assets, shot));
  }
  fs.copyFileSync(path.join(repoRoot, "app", "src-tauri", "icons", "128x128@2x.png"), path.join(assets, "icon.png"));

  const write = (pagePath, html) => {
    const file = path.join(outDir, pagePath, "index.html");
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, html);
  };
  for (const lang of Object.keys(LANGS)) write(LANGS[lang].help, renderIndex(lang, articles));
  for (const article of articles) write(articlePath(article), renderArticle(article, articles));
  // A text sitemap: the PII guard rejects .xml files anywhere in the repo.
  fs.writeFileSync(path.join(outDir, "sitemap.txt"), renderSitemap(articles));
  return pagePaths(articles);
}
