import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-unguarded-json-parse.mts';

const tester = typescriptRuleTester();

function flagged(code: string) {
  return { code, errors: [{ messageId: 'unguarded' }] };
}

tester.run('no-unguarded-json-parse', rule, {
  valid: [
    'const value = JSON.parse(this.#store.getItem("k"));',
    'const value = JSON.parse(getStore().getItem("k"));',
    'const value = JSON.parse(sources[name]());',
    'const value = JSON.parse(sources[0]());',
    'socket[0]("message", (raw) => JSON.parse(raw));',
    'const value = JSON.parse(load());',
    'const value = JSON.parse(await getResponse().text());',
    'const value = JSON.parse(readFileSync());',
    'socket[subscribe]("message", (raw) => JSON.parse(raw));',
    'const value = JSON.parse(nowhere);',
    'import raw from "./raw"; const value = JSON.parse(raw);',
    'const text: string = String(text); const value = JSON.parse(text);',
    {
      code: 'export function load() { return JSON.parse(localStorage.getItem("k") ?? "{}"); }',
      filename: 'packages/create-app/templates/auth/src/provider.ts',
    },
    {
      code: 'export function load() { return JSON.parse(localStorage.getItem("k") ?? "{}"); }',
      filename: 'docs/js/prism.min.js',
    },
    'export function load(migrationsJsonPath: string) { return JSON.parse(readFileSync(migrationsJsonPath, "utf8")); }',
    'export function load(text: string) { return JSON.parse(text); }',
    'export function load(raw: string) { return JSON.parse(raw); }',
    'export const config = JSON.parse(\'{"a":1}\');',
    'export function load(data: unknown) { return JSON.parse(JSON.stringify(data)); }',
    'export function load(file: string) { try { return JSON.parse(readFileSync(file, "utf8")); } catch { return ' +
      'undefined; } }',
    'export async function load(file: string) { try { const text = await fs.readFile(file, "utf8"); return ' +
      'JSON.parse(text); } catch (error) { log(error); return {}; } }',
    'export function load() { try { return JSON.parse(localStorage.getItem("k") ?? "{}"); } catch { return {}; } }',
    'export function load(file: string) { return fs.promises.readFile(file, "utf8").then((text) => ' +
      'JSON.parse(text)).catch(() => undefined); }',
    'export function load(file: string) { try { return [1].map(() => JSON.parse(readFileSync(file, "utf8"))); } ' +
      'catch { return []; } }',
    'export function load(key: string) { return JSON.parse(cache.getItem(key)); }',
    'export function load(key: string) { return JSON.parse(store.localStorageValue(key)); }',
    'export function load(res: Response) { return JSON.parse(parsed.text()); }',
    'socket.on("close", (data) => { JSON.parse(data); });',
    'socket.on("message", (data, other) => { JSON.parse(other); });',
    'const handler = (data) => JSON.parse(data);',
    'export function load(file: string) { const text = readFileSync(file, "utf8"); return text; }',
    'export function load(file: string) { try { run(); } catch { return JSON.parse("{}"); } }',
    'export function load() { return JSON.parse(readFileSync("package.json", "utf8")); }',
    'export function load(packageJsonPath: string) { return JSON.parse(readFileSync(packageJsonPath, "utf8")); }',
    'export function load() { return JSON.parse(readFileSync(new URL("./data.json", import.meta.url), "utf8")); }',
    'export function load() { return JSON.parse(readFileSync(0, "utf8")); }',
    {
      code: 'export function load(file: string) { return JSON.parse(readFileSync(file, "utf8")); }',
      filename: 'scripts/build.ts',
    },
    {
      code: 'export function load(file: string) { return JSON.parse(readFileSync(file, "utf8")); }',
      filename: 'rollup.config.mjs',
    },
  ],
  invalid: [
    ...[
      'work.catch(() => JSON.parse(localStorage.getItem("k")));',
      'const value = JSON.parse(localStorage.getItem("k")!);',
      'const value = JSON.parse(localStorage?.getItem("k"));',
      'const value = JSON.parse((localStorage.getItem("k") as string) || "{}");',
      'const value = JSON.parse(String(localStorage.getItem("k")));',
    ].map(flagged),
    flagged(
      'export function load(file: string) { return JSON.parse(readFileSync(file, "utf8")); }',
    ),
    flagged(
      'export async function load(file: string) { return JSON.parse(await fs.readFile(file, "utf8")); }',
    ),
    flagged(
      'export async function load(file: string) { const text = await fs.promises.readFile(file, "utf8"); return ' +
        'JSON.parse(text); }',
    ),
    flagged(
      'export function load(file: string) { return JSON.parse(readFileSync(file).toString()); }',
    ),
    flagged('export function load() { return JSON.parse(localStorage.getItem("k")!); }'),
    flagged(
      'export function load() { return JSON.parse(window.localStorage.getItem("k") || "{}"); }',
    ),
    flagged(
      'export function load() { const saved = sessionStorage.getItem("k"); return JSON.parse(saved ?? "[]"); }',
    ),
    flagged(
      'export async function load(response: Response) { return JSON.parse(await response.text()); }',
    ),
    flagged('socket.on("message", (data) => { handle(JSON.parse(data.toString())); });'),
    flagged('window.addEventListener("message", (event) => { handle(JSON.parse(event.data)); });'),
    flagged(
      'export function load(file: string) { try { run(); } finally { cleanup(); } return ' +
        'JSON.parse(readFileSync(file, "utf8")); }',
    ),
    flagged(
      'export function load(file: string) { const read = () => { try { return 1; } catch { return 2; } }; return ' +
        'JSON.parse(readFileSync(file, "utf8")); }',
    ),
    flagged(
      'export function load(file: string) { try { run(); } catch { return JSON.parse(readFileSync(file, "utf8")); } }',
    ),
    flagged(
      'export function load(file: string) { try { run(); } finally { return JSON.parse(readFileSync(file, "utf8")); ' +
        '} }',
    ),
  ],
});

const READ = 'readFileSync(file, "utf8")';
const WRAPPERS =
  'function attempt<T>(run: () => T) { try { return run(); } catch { return undefined; } } ' +
  'function valueOr<T>(run: () => T) { return attempt(run); } ';
const LONG_CHAIN =
  'function second<T>(run: () => T) { return valueOr(run); } function third<T>(run: () => T) { return second(run); } ';

tester.run('no-unguarded-json-parse guarded by a wrapper or by every caller', rule, {
  valid: [
    `${WRAPPERS}export function load(file: string) { return valueOr(() => JSON.parse(${READ})); }`,
    `function read(file: string) { return JSON.parse(${READ}); } ` +
      'export function load(file: string) { try { return read(file); } catch { return 1; } }',
    `const read = async (file: string) => JSON.parse(${READ}); ` +
      'export async function load(file: string) { try { return await read(file); } catch { return 1; } }',
  ],
  invalid: [
    `function run<T>(body: () => T) { return body(); } export function load(file: string) { return run(() => JSON.parse(${READ})); }`,
    `function run<T>(body: () => T) { try { return body(); } catch (error) { throw error; } } export function load(file: string) { return run(() => JSON.parse(${READ})); }`,
    `function run<T>(body: () => T) { try { log(); } catch { log(); } return body(); } export function load(file: string) { return run(() => JSON.parse(${READ})); }`,
    `export function read(file: string) { return JSON.parse(${READ}); } export function load(file: string) { try { return read(file); } catch { return 1; } }`,
    `function read(file: string) { return JSON.parse(${READ}); } export function load(file: string) { try { return read(file); } catch { return 1; } } export const again = () => read('a');`,
    `function read(file: string) { return JSON.parse(${READ}); } export function load(file: string) { try { return later(() => read(file)); } catch { return 1; } }`,
    `function read(file: string) { return JSON.parse(${READ}); } export const settings = read('a');`,
    `function read(file: string) { return JSON.parse(${READ}); } export function load(file: string) { try { return read(file); } finally { close(); } }`,
    `function read(file: string) { return JSON.parse(${READ}); } export function load(file: string) { try { return read(file); } catch (error) { throw wrap(error); } }`,
    `function read(file: string) { return JSON.parse(${READ}); } export function load(file: string) { try { return open(file); } catch { return read(file); } }`,
    `const read = async (file: string) => JSON.parse(${READ}); export function load(file: string) { try { return read(file); } catch { return 1; } }`,
    `${WRAPPERS}export function load(file: string) { return valueOr(async () => JSON.parse(${READ})); }`,
    `export function load(file: string, run: (body: () => unknown) => unknown) { return run(() => JSON.parse(${READ})); }`,
    `export function load(file: string) { return (() => JSON.parse(${READ}))(); }`,
    `export function load(file: string) { return run(() => JSON.parse(${READ})); }`,
    `function run() { return 1; } export function load(file: string) { return run(() => JSON.parse(${READ})); }`,
    `function run<T>(body: () => T) { const kept = body; try { return kept(); } catch { return 1; } } export function load(file: string) { return run(() => JSON.parse(${READ})); }`,
    `${WRAPPERS}${LONG_CHAIN}export function load(file: string) { return third(() => JSON.parse(${READ})); }`,
  ].map(flagged),
});
