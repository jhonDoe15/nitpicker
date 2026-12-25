import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { missing, timeoutRule as rule } from './test-support/timeout-rule.mts';

const HEAD = 'import https from "node:https";\nconst read = (res) => res.resume();';

function send(body: string): string {
  return `${HEAD}\nexport function send(url: string, ms, signal) {\n  ${body}\n}`;
}

function sent(body: string): string {
  return send(`const req = https.request(url, read);\n  ${body}\n  req.end();`);
}

function client(rest: string): string {
  return `${HEAD}\nexport class Client {\n  send(url: string) {\n    this.req = https.get(url, read);\n  }\n  ${rest}\n}`;
}

const SILENT = [
  send('let req; req = https.get(url, read); req.setTimeout(ms, () => req.destroy());'),
  send('return https.get(url, read).on("socket", (socket) => socket.setTimeout(ms));'),
  sent('req.on("error", read).on("socket", (socket) => { socket.setTimeout(ms); });'),
  sent('const limit = (socket) => socket.setTimeout(ms); req.on("socket", limit);'),
  sent('req.once("socket", () => { setTimeout(() => req.destroy(), ms); });'),
  sent(
    'const timer = setTimeout(() => req.destroy(), ms); req.on("close", () => clearTimeout(timer));',
  ),
  sent(
    'const stop = () => { req.destroy(new Error("late")); }; signal.addEventListener("abort", stop);',
  ),
  sent('function stop() { req.abort(); } req.on("error", stop); setTimeout(stop, ms);'),
  sent('const stop = () => req.destroy(); const late = () => stop(); setTimeout(late, ms);'),
  sent('signal.onabort = () => req.destroy();'),
  client('stop() {\n    this.req.setTimeout(5);\n  }'),
  client('stop() {\n    this.req?.destroy();\n  }'),
  `${HEAD}\nlet req;\nexport function send(url: string) {\n  req = https.get(url, read);\n}\nexport function stop() {\n  req.destroy();\n}`,
  `${HEAD}\nlet req;\nexport function send(url: string) {\n  req = https.get(url, read);\n}\nexport default function () {\n  req.destroy();\n}`,
  'import got from "got";\nexport const run = (url) => got(url, { timeout: { socket: 1000 } });',
  'import got from "got";\nexport const run = (url) => got(url, { timeout: { connect: 100, socket: 1000 } });',
  client(
    'again(url: string) {\n    this.req = https.get(url, read);\n  }\n  stop() {\n    this.req.destroy();\n  }',
  ),
];

const REPORTED = [
  sent('req.on("error", () => { req.destroy(); });'),
  sent('const fail = () => { req.destroy(); }; req.on("error", fail);'),
  sent('const fail = () => { req.destroy(); }; req.on("error", () => fail());'),
  sent('const again = () => { req.destroy(); again(); }; req.on("response", again);'),
  sent('req.on("timeout", () => req.destroy());'),
  sent('req.on("socket", (socket) => socket.setNoDelay());'),
  sent('req.on("socket", more);'),
  sent('other.on("socket", (socket) => socket.setTimeout(ms));'),
  sent('if (ms) req.destroy();'),
  send('const req = https.get(url, (res) => { setTimeout(() => req.destroy(), ms); });'),
  send('const seen = () => { req.destroy(); }; const req = https.get(url, seen);'),
  send('const { req } = https.get(url, read); req.setTimeout(ms);'),
  send('more.req = https.get(url, read); more.req.setTimeout(ms);'),
  client('stop() {\n    this.other.destroy();\n  }'),
  `${client('')}\nexport class Other {\n  stop() {\n    this.req.destroy();\n  }\n}`,
  `${HEAD}\nexport function send(url: string) {\n  this.req = https.get(url, read);\n}`,
];

typescriptRuleTester().run('require-http-timeout with a request ended in another way', rule, {
  valid: SILENT,
  invalid: REPORTED.map((code) => ({
    code,
    errors: missing(code.includes('https.request') ? 'http.request()' : 'http.get()'),
  })),
});
