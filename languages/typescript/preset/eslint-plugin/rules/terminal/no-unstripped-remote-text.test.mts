import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-unstripped-remote-text.mts';

const tester = typescriptRuleTester();
const HEAD = 'import { stripVTControlCharacters } from "node:util";\n';

function flagged(code: string, count = 1) {
  return {
    code: HEAD + code,
    errors: Array.from({ length: count }, () => ({ messageId: 'stripControls' })),
  };
}

function allowed(code: string) {
  return { code: HEAD + code };
}

tester.run('no-unstripped-remote-text', rule, {
  valid: [
    allowed('const res = await fetch(u); getStream().write(await res.text());'),
    allowed('const res = await fetch(u); const body = await res.json(); console.log(body);'),
    allowed('socket.on("message", (data) => console.log(data));'),
    allowed(`socket.on("message", (data) => this.logger.debug(\`got \${data.text}\`));`),
    allowed(`const res = await fetch(u); console.log(\`\${res.status} \${res.statusText}\`);`),
    allowed(
      'socket.on("console", (payload) => logger.info(stripVTControlCharacters(payload.text)));',
    ),
    allowed(
      'const res = await fetch(u); const body = await res.json(); console.log(`Deployed: ' +
        `\${stripVTControlCharacters(body.name)}\`);`,
    ),
    allowed(
      'const res = await fetch(u); const body = await res.text(); console.log(JSON.stringify(body));',
    ),
    allowed('const res = await fetch(u); console.log(res.status);'),
    allowed('const res = await axios.get(u); console.log(res.status, res.headers);'),
    allowed('socket.on("close", (code) => console.log(code));'),
    allowed('socket.on("error", (error) => console.error(error));'),
    allowed('emitter.on("message", (m) => console.log(m));'),
    allowed('const body = await res.json(); console.log(body.name);'),
    allowed('const config = await load(); console.log(config.name);'),
    {
      code: 'const res = await fetch(u); const body = await res.json(); console.log(body.name);',
    },
    {
      code:
        'import { x } from "node:fs"; const res = await fetch(u); const t = await res.text(); document.title = ' +
        't; console.log(t);',
    },
  ],
  invalid: [
    flagged('socket.on("console", (payload) => logger.info(payload.text));'),
    flagged('ws.on("message", (data) => console.log(data.toString()));'),
    flagged(
      `const res = await fetch(u); const body = await res.json(); console.log(\`Deployed: \${body.name}\`);`,
    ),
    flagged('const res = await axios.post(u, x); console.log("Deployed: " + res.data.name);'),
    flagged('const { data } = await axios.get(u); process.stdout.write(data.message);'),
    flagged('const res = await fetch(u); process.stderr.write(await res.text());'),
    flagged(
      'const res = await fetch(u); const text = await res.text(); console.error(text, text);',
      2,
    ),
    flagged('import.meta.hot.on("vite:console", ({ text }) => console.log(text));'),
  ],
});

const socket = (event: string, handler: string) => `ws.on(${event}, ${handler});`;

tester.run('no-unstripped-remote-text sources', rule, {
  valid: [
    allowed('console[how](await (await fetch(u)).text());'),
    allowed('console.log((await load())());'),
    allowed('console.log((await factory()()).data);'),
    allowed('console.log((await res[how]()).data);'),
    allowed('const a = await fetch(u); console.log(a[how]);'),
    allowed('const { [key]: value } = await fetch(u); console.log(value);'),
    allowed(socket('"message"', 'onMessage')),
    allowed(socket('event', 'function () { console.log("x"); }')),
    allowed(socket('"message"', '(first, data) => console.log(`${data}`)')),
    allowed('ws.on("message", ...[(data) => console.log(`${data}`)]);'),
    allowed('getSocket()().on("message", (data) => console.log(`${data}`));'),
    allowed('function handle(data) { console.log(`${data}`); }'),
    allowed(
      'const a = fetch(u); const b = a; const c = b; const d = c; const e = d; const f = e; const g = f; console.log(g.data);',
    ),
  ],
  invalid: [
    flagged('console.log(String(await (await fetch(u)).text()));'),
    flagged('const { name } = await (await fetch(u)).json(); console.log(name);'),
    flagged('console.log((await (await fetch(u)).text()));'),
    flagged(socket('event', '(data) => console.log(`${data}`)')),
    flagged(socket('"message"', '({ text }) => console.log(text)')),
  ],
});

tester.run('no-unstripped-remote-text: a list pattern', rule, {
  valid: [allowed('const [first] = await fetch(u); console.log(first);')],
  invalid: [],
});
