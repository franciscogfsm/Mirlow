import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const read = file => readFileSync(new URL("../apps/web/out/" + file, import.meta.url), "utf8");
const origin = "https://mirlow.vercel.app";
const xml = read("sitemap.xml");
const pages = new Map();
for (const [, block] of xml.matchAll(/<url>([\s\S]*?)<\/url>/g)) {
  const url = block.match(/<loc>(.*?)<\/loc>/)[1];
  assert(url.startsWith(origin + "/") && url.endsWith("/") && !pages.has(url), url);
  pages.set(url, Object.fromEntries([...block.matchAll(/hreflang="([^"]+)" href="([^"]+)"/g)].map(m => m.slice(1))));
}
assert(pages.size > 0);
const robots = read("robots.txt");
assert.match(robots, /User-Agent: \*\s+Allow: \/\s/i);
assert(!/disallow:/i.test(robots) && robots.includes(origin + "/sitemap.xml"));
assert.match(read("stats/index.html"), /name="robots" content="noindex/);
const titles = new Set(), descriptions = new Set(), links = new Set();
let graphs = 0, anchors = 0;
for (const [url, languages] of pages) {
  const path = new URL(url).pathname;
  const html = read(path.slice(1) + "index.html");
  const lang = path.startsWith("/pt/") ? "pt-PT" : "en";
  assert(html.includes('<html lang="' + lang + '"'), url);
  assert(html.includes('name="robots" content="index, follow"'), url);
  assert.deepEqual([...html.matchAll(/rel="canonical" href="([^"]+)"/g)].map(m=>m[1]), [url]);
  const alternates = Object.fromEntries([...html.matchAll(/rel="alternate" hreflang="([^"]+)" href="([^"]+)"/gi)].map(m => m.slice(1)));
  assert.deepEqual(alternates, languages, url);
  assert.equal(languages[lang], url);
  assert.equal(languages["x-default"], languages.en);
  assert.equal(languages.pt, languages["pt-PT"]);
  for (const target of Object.values(languages)) assert.deepEqual(pages.get(target), languages, url);
  titles.add(html.match(/<title>(.+?)<\/title>/)[1]);
  descriptions.add(html.match(/name="description" content="([^"]+)"/)[1]);
  const body = html.replace(/<script\b[^>]*>[\s\S]*?<\/script>/g, "");
  for (const tag of ["h1", "main"]) assert.equal(body.split("<" + tag).length, 2, url + " " + tag);
  for (const [, href] of body.matchAll(/<a\b[^>]*?href="([^"]+)"/g)) {
    const target = new URL(href, url);
    if (target.origin !== origin || ["/download/", "/download/web/"].includes(target.pathname)) continue;
    const dest = origin + target.pathname;
    assert(pages.has(dest), url + " -> " + dest);
    links.add(dest);
    anchors++;
  }
  for (const [, json] of html.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g)) {
    const graph = JSON.parse(json)["@graph"];
    graphs++;
    if (path === "/" || path === "/pt/") {
      const app = graph.find(node => node["@type"] === "SoftwareApplication");
      assert.equal(app.offers.price, "0");
      assert.equal(app.downloadUrl.length, 2);
      assert(body.includes(app.softwareVersion) && body.includes("28 ms"), url);
    }
  }
}
assert.equal(titles.size, pages.size);
assert.equal(descriptions.size, pages.size);
assert.equal(links.size, pages.size);
console.log({ pages: pages.size, uniqueTitles: titles.size, uniqueDescriptions: descriptions.size, anchors, graphs });
