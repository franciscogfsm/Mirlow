import { readFileSync } from "node:fs";
import assert from "node:assert/strict";

const root = new URL("../apps/web/out/", import.meta.url);
const key = "87667b90048b48e7853d0149068fa7c0";
const origin = "https://mirlow.vercel.app";
const keyLocation = origin + "/" + key + ".txt";
const sitemap = readFileSync(new URL("sitemap.xml", root), "utf8");
const urls = [...sitemap.matchAll(/<loc>(.*?)<\/loc>/g)].map(m => m[1]);
const args = process.argv.slice(2);
const submit = args.includes("--submit");
const paths = args.filter(arg => arg !== "--submit");
assert(paths.length, "Supply changed canonical paths, e.g. / /pt/");
const urlList = [...new Set(paths.map(path => origin + path))];
assert(urlList.every(url => urls.includes(url)), "Unknown canonical URL");
assert.equal(readFileSync(new URL(key + ".txt", root), "utf8").trim(), key);
const payload = { host: new URL(origin).host, key, keyLocation, urlList };
if (!submit) console.log("Dry run", urlList);
else {
  const proof = await fetch(keyLocation, {redirect: "error"});
  assert(proof.ok && (await proof.text()).trim() === key, "Deploy the key first");
  for (const url of urlList) {
    const page = await fetch(url, {redirect: "error"});
    assert(page.ok && (await page.text()).includes('rel="canonical" href="' + url + '"'), url);
  }
  const response = await fetch("https://api.indexnow.org/indexnow", {
    method: "POST", headers: {"Content-Type":"application/json"}, body: JSON.stringify(payload),
  });
  assert(response.ok, "IndexNow HTTP " + response.status);
  console.log("IndexNow HTTP", response.status, urlList.length);
}
