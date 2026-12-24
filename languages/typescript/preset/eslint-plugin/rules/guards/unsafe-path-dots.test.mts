import { typescriptRuleTester, ruleModule } from '../../test-support/rule-tester.mts';
import { rule } from './no-unsafe-path-join.mts';

typescriptRuleTester().run('no-unsafe-path-join: a name with every dot replaced', rule, {
  valid: [
    ...[
      'path.join("/srv", name.replaceAll(".", "/"))',
      'path.join("/srv", `${name.replace(/\\./g, "_")}.java`)',
      '"/srv/" + name.replaceAll(".", "")',
      'path.join("/srv", "." + name.replaceAll(".", ""))',
    ].map(
      (built) =>
        `import { readFileSync } from "node:fs"; import path from "node:path"; export function f(name) { return readFileSync(${built}); }`,
    ),
    'import { readFileSync } from "node:fs"; import path from "node:path"; export function f(name) { const file = `${name.replaceAll(".", "/")}.java`; return readFileSync(path.join("/srv", file)); }',
  ],
  invalid: [
    ...[
      'path.join("/srv", name.replace(".", "/"))',
      'path.join("/srv", name.replace(/\\./, "/"))',
      'path.join("/srv", name.replaceAll(".", "."))',
      'path.join("/srv", name.replaceAll(".", "$&"))',
      'path.join("/srv", name.replaceAll(".", "/").replaceAll("/", "."))',
      'path.resolve("/srv", name.replaceAll(".", "/"))',
      'path.join("/srv", name.replace(/\\./gy, ""), "x")',
      'path.join("/srv", `.${name.replaceAll(".", "")}.`, "x")',
      'path.join("/srv", "." + name.replaceAll(".", "") + ".")',
    ].map((built) => ({
      code: `import { readFileSync } from "node:fs"; import path from "node:path"; export function f(name) { return readFileSync(${built}); }`,
      errors: [{ messageId: 'unsafePath' as const }],
    })),
  ],
});
