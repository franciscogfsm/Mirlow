// Vercel Node function. Only fixed labels reach the application log.
const allowed = new Set([
  "arrival.chatgpt", "arrival.perplexity", "arrival.gemini", "arrival.copilot",
  "arrival.claude", "click.windows", "click.linux",
]);

export default function events(req, res) {
  res.setHeader("Cache-Control", "no-store");
  if (req.method !== "POST") return res.status(405).end();
  if (req.headers.origin !== "https://" + req.headers.host ||
      !allowed.has(req.body)) return res.status(400).end();
  if (req.headers.dnt !== "1" && req.headers["sec-gpc"] !== "1") {
    console.info("mirlow.metric", req.body);
  }
  return res.status(204).end();
}
