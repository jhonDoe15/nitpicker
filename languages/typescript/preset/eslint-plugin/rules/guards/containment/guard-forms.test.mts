import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../no-unsafe-path-join.mts';

const tester = typescriptRuleTester();
const HEAD = 'import fs from "node:fs"; import path from "node:path"; ';
const REAL = `${HEAD}export async function f(root, name) { const real = fs.realpathSync(path.join(root, name)); `;
const CHECK = 'if (!real.startsWith(base + path.sep)) { return; } }';
const OUTSIDE = '!file.startsWith("/srv" + path.sep)';

function guarded(helper: string, call: string): string {
  return `${HEAD}${helper} export function f(name) { const file = path.join("/srv", name); ${call}; return fs.readFileSync(file); }`;
}

function cases(codes: readonly string[]) {
  return codes.map((code) => ({ code }));
}

function unsafe(codes: readonly string[]) {
  return codes.map((code) => ({ code, errors: [{ messageId: 'unsafePath' }] }));
}

tester.run('no-unsafe-path-join: helpers that throw for a path outside', rule, {
  valid: cases([
    guarded(`function check(file) { if (${OUTSIDE}) throw new Error(); }`, 'check(file)'),
    guarded(
      `function check(file) { if (${OUTSIDE}) { throw new Error(); } }`,
      'check(file, ...rest)',
    ),
  ]),
  invalid: unsafe([
    guarded('', 'check(file)'),
    guarded(`function check(file) { if (${OUTSIDE}) throw new Error(); }`, 'check(...rest, file)'),
    guarded(
      `function check(file) {} function check(file) { if (${OUTSIDE}) throw new Error(); }`,
      'check(file)',
    ),
    guarded(`function check({ file }) { if (${OUTSIDE}) throw new Error(); }`, 'check(file)'),
    guarded('const check = (file) => file;', 'check(file)'),
  ]),
});

tester.run('no-unsafe-path-join: what may stand between a realpath and its check', rule, {
  valid: cases([
    `${REAL}const base = (await fs.realpathSync(root)) + path.sep; ${CHECK}`,
    `${REAL}const base = config.root; ${CHECK}`,
    `${HEAD}function check(file) { if (${OUTSIDE}) throw new Error(); } export function f(root, name) { const real = fs.realpathSync(path.join(root, name)); check(real); }`,
  ]),
  invalid: unsafe([
    `${REAL}const base = config[root]; ${CHECK}`,
    `${REAL}const base = root - 1; ${CHECK}`,
    `${REAL}const base = \`\${root}\`; ${CHECK}`,
    `${REAL} }`,
  ]),
});

const TRIED = `${HEAD}export function f(root, name) { let real;`;
const RESOLVE = 'real = fs.realpathSync(path.join(root, name));';
const LEAVE = 'if (!real.startsWith(root + path.sep)) { return; } return fs.readFileSync(real); }';

tester.run('no-unsafe-path-join: a realpath in a try whose catch leaves', rule, {
  valid: cases([
    `${TRIED} try { ${RESOLVE} } catch { return; } ${LEAVE}`,
    `${TRIED} try { ${RESOLVE} } catch (error) { log(error); throw error; } ${LEAVE}`,
    `${HEAD}import { realpath } from "node:fs/promises"; export async function f(root, name) { let real; try { real = await realpath(path.join(root, name)); } catch { return; } ${LEAVE}`,
  ]),
  invalid: unsafe([
    `${TRIED} try { ${RESOLVE} } catch { log(); } ${LEAVE}`,
    `${TRIED} try { ${RESOLVE} } catch {} ${LEAVE}`,
    `${TRIED} try { ${RESOLVE} } finally { log(); } ${LEAVE}`,
    `${TRIED} try { ${RESOLVE} } catch { return; } finally { log(real); } ${LEAVE}`,
    `${TRIED} try { ${RESOLVE} fs.readFileSync(real); } catch { return; } ${LEAVE}`,
    `${TRIED} try { log(); } catch { ${RESOLVE} } ${LEAVE}`,
    `${TRIED} const read = () => fs.readFileSync(real); try { ${RESOLVE} } catch { return; } ${LEAVE}`,
    `${TRIED} try { ${RESOLVE} } catch { return; } fs.readFileSync(real); ${LEAVE}`,
    `${TRIED} try { ${RESOLVE} } catch { return; } if (!real.startsWith(root + path.sep)) { return; } real = other; return fs.readFileSync(real); }`,
    `${HEAD}export function f(root, name) { let real = root; try { ${RESOLVE} } catch { return; } ${LEAVE}`,
    `${TRIED} if (name) { try { ${RESOLVE} } catch { return; } ${LEAVE} }`,
    `${TRIED} ${RESOLVE} ${LEAVE}`,
    `${HEAD}export function f(root, name, held) { try { held.real = fs.realpathSync(path.join(root, name)); } catch { return; } }`,
  ]),
});

const INSIDE = 'real.startsWith(root + path.sep)';

tester.run('no-unsafe-path-join: a realpath used only where it is inside', rule, {
  valid: cases([
    `${REAL}if (${INSIDE}) { return fs.readFileSync(real); } }`,
    `${REAL}if (${INSIDE} && fs.existsSync(real)) { return fs.readFileSync(real); } return; }`,
    `${REAL}const shown = path.basename(real); if (${INSIDE}) { return shown; } }`,
    `${REAL}const other = path.basename(root); if (${INSIDE}) { return real; } return other; }`,
  ]),
  invalid: unsafe([
    `${REAL}if (!${INSIDE}) { fs.readFileSync(real); return; } return real; }`,
    `${REAL}if (${INSIDE}) { log(); } return fs.readFileSync(real); }`,
    `${REAL}if (${INSIDE}) { return 1; } else { return fs.readFileSync(real); } }`,
    `${REAL}if (fs.existsSync(real) && ${INSIDE}) { return fs.readFileSync(real); } }`,
    `${REAL}if (${INSIDE} || name) { return fs.readFileSync(real); } }`,
    `${REAL}const sibling = path.join(real, name); if (${INSIDE}) { return 1; } return sibling; }`,
    `${HEAD}export function f(root, name) { function load() { return fs.readFileSync(real); } const real = fs.realpathSync(path.join(root, name)); if (${INSIDE}) { return load(); } return load(); }`,
    `${REAL}while (${INSIDE}) { return fs.readFileSync(real); } }`,
  ]),
});

const LEAVES_BASE = 'real !== root && !real.startsWith(root + path.sep)';
const HOLDS_BASE = 'real === root || real.startsWith(root + path.sep)';
const READS = 'return fs.readFileSync(real);';

tester.run('no-unsafe-path-join: a check that lets the base itself through', rule, {
  valid: cases([
    `${REAL}if (${LEAVES_BASE}) { return; } ${READS} }`,
    `${REAL}if (!real.startsWith(\`\${root}/\`) && root != real) { return; } ${READS} }`,
    `${REAL}if (!(${HOLDS_BASE})) { return; } ${READS} }`,
    `${REAL}if (${HOLDS_BASE}) { ${READS} } }`,
    `${REAL}if ((${HOLDS_BASE}) && fs.existsSync(real)) { ${READS} } }`,
    `${REAL}if (!name || (${LEAVES_BASE})) { return; } ${READS} }`,
    `${REAL}const base = root + path.sep; if (real !== root && !real.startsWith(base)) { return; } ${READS} }`,
    `${REAL}if (real === root.dir || real.startsWith(\`\${root.dir}\${path.sep}\`)) { ${READS} } }`,
    `${HEAD}class Files { read(name) { const real = fs.realpathSync(path.join(this.root, name)); if (real !== this.root && !real.startsWith(this.root + path.sep)) { return; } ${READS} } }`,
    `${HEAD}export function f(name) { const real = fs.realpathSync(path.join(__dirname, name)); if (real !== __dirname && !real.startsWith(__dirname + path.sep)) { return; } ${READS} }`,
    `${HEAD}export function f(root, name) { const full = path.join(root, name); if (full !== root && !full.startsWith(root + path.sep)) { return; } return fs.readFileSync(full); }`,
  ]),
  invalid: unsafe([
    `${REAL}if (real !== name && !real.startsWith(root + path.sep)) { return; } ${READS} }`,
    `${REAL}if (real !== "/etc" && !real.startsWith(root + path.sep)) { return; } ${READS} }`,
    `${REAL}if (real === root && !real.startsWith(root + path.sep)) { return; } ${READS} }`,
    `${REAL}if (name !== root && !real.startsWith(root + path.sep)) { return; } ${READS} }`,
    `${REAL}if (${LEAVES_BASE} && name) { return; } ${READS} }`,
    `${REAL}if (real === root || real.startsWith(root)) { ${READS} } }`,
    `${REAL}if (real === root || real.startsWith(root + "x/")) { ${READS} } }`,
    `${REAL}if (real === root || name) { ${READS} } }`,
    `${REAL}if (real === root.dir || real.startsWith(name.dir + path.sep)) { ${READS} } }`,
    `${REAL}if (real === root.dir || real.startsWith(root.home + path.sep)) { ${READS} } }`,
    `${REAL}if (real === root[0] || real.startsWith(root[1] + path.sep)) { ${READS} } }`,
    `${REAL}if (real === root || real.startsWith(\`\${root}\${name}/\`)) { ${READS} } }`,
    `${REAL}if (real === root || real.startsWith(\`/\${root}/\`)) { ${READS} } }`,
    `${REAL}if (real === root || real.startsWith("/srv/")) { ${READS} } }`,
    `${HEAD}class Files { #root; read(name) { const real = fs.realpathSync(path.join(this.root, name)); if (real !== this.#root && !real.startsWith(this.root + path.sep)) { return; } ${READS} } }`,
  ]),
});

tester.run('no-unsafe-path-join: names without dots', rule, {
  valid: cases([
    `${HEAD}export const f = (name) => fs.readFileSync(path.join("/srv", tag\`\\u.\${name.replaceAll(".", "")}\`));`,
  ]),
  invalid: unsafe([
    `${HEAD}export const f = (name) => fs.readFileSync(path.join("/srv", name.replaceAll(dot, "")));`,
    `${HEAD}export const f = (name) => fs.readFileSync(path.join("/srv", name.replaceAll(".", other)));`,
    `${HEAD}export const f = (name) => fs.readFileSync(path.join("/srv", name.trim()));`,
  ]),
});
