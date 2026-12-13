import assert from "node:assert/strict";
import events from "../api/events.mjs";

const received = [];
const log = console.info;
function send(body, headers = {}, method = "POST") {
  let status;
  events({
    method, body, headers: {host: "example.org", origin: "https://example.org", ...headers},
  }, {
    setHeader() {},
    status(code) { status = code; return this; },
    end() {},
  });
  return status;
}
try {
  console.info = (...args) => received.push(args);
  assert.equal(send("arrival.chatgpt"), 204);
  assert.equal(send("click.windows"), 204);
  assert.equal(send("click.linux", {dnt: "1"}), 204);
  assert.equal(send("arrival.gemini", {"sec-gpc": "1"}), 204);
  assert.equal(send("click.windows", {origin: "https://other.example"}), 400);
  assert.equal(send("arrival.chatgpt?extra=1"), 400);
  assert.equal(send("click.windows", {}, "GET"), 405);
  assert.deepEqual(received, [["mirlow.metric", "arrival.chatgpt"], ["mirlow.metric", "click.windows"]]);
} finally {
  console.info = log;
}
console.log("7 event checks passed");
