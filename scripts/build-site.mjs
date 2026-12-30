// Builds the project website into a folder (default: _site). The Website
// workflow publishes that folder to GitHub Pages.
// Usage: node scripts/build-site.mjs [output folder]
// To look at the result, open <output folder>/index.html in a browser.
import path from "node:path";
import { fileURLToPath } from "node:url";
import { buildSite } from "./site-lib.mjs";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const outDir = path.resolve(process.argv[2] ?? "_site");
const pages = buildSite(repoRoot, outDir);
console.log(`Website: ${pages.length} pages written to ${outDir}`);
