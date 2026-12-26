import { describe, expect, it } from 'vitest';
import { configuredRuleTester } from '../../test-support/rule-tester.mts';
import { ruleMessages } from '../../test-support/engine-cases/asked/asked-rule.mts';

const tester = configuredRuleTester({
  languageOptions: { ecmaVersion: 'latest', sourceType: 'module' },
});
const filename = '/repo/src/main/main.js';

tester.run('report-module-load-effects for style and asset imports', {
  valid: [
    "import './index.css';",
    "import './theme.scss';",
    "import './theme.sass';",
    "import './theme.less';",
    "import './theme.styl';",
    "import './theme.pcss';",
    "import '../styles/global.css';",
    "import 'normalize.css';",
    "import './index.css?inline';",
    "import styles from './panel.module.css';",
  ].map((code) => ({ filename, code })),
  invalid: [
    "import './polyfill.js';",
    "import 'reflect-metadata';",
    "import './css';",
    "import './index.css.js';",
    "import './stylesheet';",
    "import './x.cssx';",
  ].map((code) => ({ filename, code, errors: [{ messageId: 'sideEffectImport' }] })),
});

tester.run('report-module-load-effects for test setup files', {
  valid: [
    '/repo/src/setupTests.ts',
    '/repo/plugins/catalog/src/setup-tests.tsx',
    '/repo/test/setup_jest.ts',
    '/repo/packages/ui/test-setup.ts',
    '/repo/jest.setup.after-env.js',
    '/repo/vitest.setup.mts',
  ].map((setupFile) => ({
    filename: setupFile,
    code: "import '@testing-library/jest-dom';\nprocess.env.TZ = 'UTC';\nconfigure({ testIdAttribute: 'id' });",
  })),
  invalid: [
    {
      filename: '/repo/src/setupTests.ts',
      code: "if (process.env.CI) { configure({ testIdAttribute: 'id' }); }",
      errors: [{ messageId: 'topLevelControl' }],
    },
    {
      filename: '/repo/src/setup.ts',
      code: "import './polyfill';",
      errors: [{ messageId: 'sideEffectImport' }],
    },
    {
      filename: '/repo/src/main.ts',
      code: "import './polyfill';\nconfigure({ testIdAttribute: 'id' });",
      errors: [{ messageId: 'sideEffectImport' }, { messageId: 'topLevelExpression' }],
    },
  ],
});

describe('module-load messages name the entry point exception', () => {
  it('names layout.entryPoints on every top-level effect but static blocks', () => {
    const hint =
      " Move the work into a function that the app entry calls. The entry (the module script in Vite's " +
      'index.html, else src/main.tsx, and the NestJS entry in nest-cli.json) is detected; for another entry ' +
      'file, list it under `layout.entryPoints` in nitpicker.config.json.';
    expect(ruleMessages('report-module-load-effects')).toEqual({
      sideEffectImport: `Side-effect-only import executes code during module loading.${hint}`,
      staticBlock: 'Static initialization block executes during module loading.',
      topLevelAwait: `Top-level await delays and executes work during module loading.${hint}`,
      topLevelControl: `Top-level {{kind}} executes control flow during module loading.${hint}`,
      topLevelExpression: `Top-level expression executes work during module loading.${hint}`,
      importTimeEffect:
        '`{{call}}` runs when the module is imported. Move it into a function and call that from the composition root, passing the result in. An exception fits only when it must run at import.',
    });
  });
});

const script = '/repo/scripts/report.mjs';
const urlImport = "import { pathToFileURL } from 'node:url';";
const control = [{ messageId: 'topLevelControl' }];

tester.run('report-module-load-effects for main guards', {
  valid: [
    'if (import.meta.main) { await main(process.argv.slice(2)); }',
    `${urlImport} if (import.meta.url === pathToFileURL(process.argv[1]).href) { await run(); }`,
    [
      urlImport,
      "import { realpathSync } from 'node:fs';",
      'if (pathToFileURL(realpathSync(process.argv[1])).href === import.meta.url) { await run(); }',
    ].join(' '),
    [
      "import { pathToFileURL } from 'url';",
      'if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href)',
      '{ for (const name of names) { await check(name); } }',
    ].join(' '),
    ...["import url from 'node:url';", "import * as url from 'url';"].map(
      (line) => `${line} if (import.meta.url === url.pathToFileURL(process.argv[1]).href) run();`,
    ),
    [
      "import * as fs from 'node:fs';",
      "import url from 'node:url';",
      'if (import.meta.url === url.pathToFileURL(fs.realpathSync(process.argv[1])).href) run();',
    ].join(' '),
    'if (require.main === module) { run(); }',
    'if (process.argv[1] && import.meta.url === `file://${process.argv[1]}`) { run(); }',
    "import process from 'node:process'; if (import.meta.url === process.argv[1]) { await run(); }",
  ].map((code) => ({ filename: script, code })),
  invalid: [
    {
      code: 'if (import.meta.env.DEV) { await connect(); }',
      errors: [{ messageId: 'topLevelControl' }, { messageId: 'topLevelAwait' }],
    },
    {
      code: 'if (import.meta.main) { await run(); } else { await other(); }',
      errors: [
        { messageId: 'topLevelControl' },
        { messageId: 'topLevelAwait' },
        { messageId: 'topLevelAwait' },
      ],
    },
    ...[
      'if (import.meta.url === node.url.pathToFileURL(process.argv[1]).href) { await connect(); }',
      'if (import.meta.url) { await connect(); }',
      'if (import.meta.url.endsWith(name)) { await connect(); }',
      'if (require.main) { await connect(); }',
      'if (ready && import.meta.main) { await connect(); }',
    ].map((code) => ({
      code,
      errors: [{ messageId: 'topLevelControl' }, { messageId: 'topLevelAwait' }],
    })),
    {
      code: 'if (import.meta.main) { run(); }\nsetup();',
      errors: [{ messageId: 'topLevelExpression' }],
    },
    ...[
      'if (loadAll(process.argv[1]) && import.meta.main) { x(); }',
      'if ((() => { fetch("x"); return process.argv[1]; })() && import.meta.main) {}',
      'if (import.meta.main && process.argv[1] !== load()) { x(); }',
      'if (import.meta.url === (process.argv[1], import.meta.url)) { fetch("x"); }',
      'if (import.meta.url === [process.argv[1], import.meta.url][1]) { fetch("x"); }',
      'if (import.meta.url === (process.argv[1] ? import.meta.url : import.meta.url)) { fetch("x"); }',
      'if (import.meta.url === process.argv[2]) { fetch("x"); }',
      'if (import.meta.url === toHref(process.argv[1]).href) { fetch("x"); }',
      'if (import.meta.url === `${process.argv[1]}`) { fetch("x"); }',
      [
        'const cfg = { process: { argv: [0, import.meta.url] } };',
        'if (import.meta.url === cfg.process.argv[1]) { fetch("x"); }',
      ].join(' '),
      'if (x.require.main === module) { fetch("x"); }',
      'const require = { main: 1 }, module = 1; if (require.main === module) { fetch("x"); }',
      'const process = { argv: [0, import.meta.url] }; if (import.meta.url === process.argv[1]) { fetch("x"); }',
      "import { argv } from 'node:process'; const process = { argv }; if (import.meta.url === process.argv[1]) {}",
      [
        'function pathToFileURL() { return { href: import.meta.url }; }',
        'if (import.meta.url === pathToFileURL(process.argv[1]).href) { fetch("x"); }',
      ].join(' '),
      [
        "import { pathToFileURL } from './url.mjs';",
        'if (import.meta.url === pathToFileURL(process.argv[1]).href) { fetch("x"); }',
      ].join(' '),
      ...[
        "import url from './url.mjs';",
        "import { url } from 'node:url';",
        "import url from 'node:fs';",
        'const url = { pathToFileURL: () => import.meta };',
        '',
      ].map(
        (line) =>
          `${line} if (import.meta.url === url.pathToFileURL(process.argv[1]).href) { fetch("x"); }`,
      ),
      "import url from 'node:url'; if (import.meta.url === url[pathToFileURL](process.argv[1]).href) { fetch('x'); }",
      "import url from 'node:url'; if (import.meta.url === url.format(process.argv[1]).href) { fetch('x'); }",
      [
        urlImport,
        "import { realpathSync } from './fs.mjs';",
        'if (import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) { fetch("x"); }',
      ].join(' '),
    ].map((code) => ({ code, errors: control })),
  ].map((entry) => ({ filename: script, ...entry })),
});

const commonJs = { filename: '/repo/lib/config.js', options: [{ commonJsExports: true }] };

tester.run('report-module-load-effects with CommonJS export assignments allowed', {
  valid: [
    'module.exports = value;',
    'module.exports.name = value;',
    'exports.name = value;',
    'function build() { class Cache { static { warm(); } } return Cache; }',
  ].map((code) => ({ ...commonJs, code })),
  invalid: [
    'module.loaded = true;',
    'exports = value;',
    'registry.name = value;',
    'module.exports += value;',
    'register(value);',
  ].map((code) => ({ ...commonJs, code, errors: [{ messageId: 'topLevelExpression' }] })),
});
