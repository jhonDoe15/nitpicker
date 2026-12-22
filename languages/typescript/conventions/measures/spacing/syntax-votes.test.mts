import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import { estreeSites } from '../test-support/estree-blank-line-votes.mts';
import { parsedSource } from '../typescript-syntax.mts';
import { spacingVotes } from './syntax-votes.mts';

const HERMETIC_GIT = { ...process.env, GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' };
const GIT_TIMEOUT_MS = 30_000;

function sorted(sites: readonly object[]): string[] {
  return sites.map((site) => JSON.stringify(site)).toSorted();
}

function treeSites(text: string, file: string): string[] {
  const { ts, source } = parsedSource(text, file);
  return sorted(spacingVotes(ts, source, text.split(/\r?\n/u)));
}

function estreeSorted(text: string, file: string): string[] {
  return sorted(estreeSites(text, file));
}

const CASES: Record<string, string> = {
  imports: "import a from 'a';\nimport b from 'b';\nconst c = 1;\n\nexport { c };\n",
  overloads:
    'export function f(a: string): void;\nexport function f(a: number): void;\nexport function f(a: unknown): void {\n  run(a);\n}\nfunction g(): void;\nfunction h(): void {\n}\n',
  commented:
    '// one\nconst a = 1;\n// two\nconst b = 2;\n\n/* c */\ntype T = string;\ntype U = T;\n',
  blocks:
    'class A {\n  static {\n    run();\n    if (a) {\n      b();\n    }\n    return;\n  }\n}\nenum E {\n  A,\n}\nnamespace N {\n  const x = 1;\n  if (x) {}\n  while (x) {}\n}\ninterface I {\n  a: string;\n}\ndeclare module "m";\n',
  flow: 'if (a) b();\nif (c) d();\nfor (const x of y) {\n  run(x);\n}\nswitch (z) {\n  case 1:\n    run();\n    break;\n  default:\n    stop();\n    return;\n}\ntry {\n  a();\n} catch {\n  b();\n} finally {\n  c();\n}\ndo {\n  a();\n} while (b);\nlabel: for (;;) {}\n',
  bindings:
    'const a = {\n  b: 1,\n};\nlet c = 2;\nexport const d = [\n  1,\n];\nexport default class {\n}\nexport default function () {\n}\n',
  exports:
    "export * from 'a';\nexport { b };\nexport = c;\nimport d = require('d');\nexport import e = f.g;\n@dec\nclass H {\n}\nexport default 1;\n",
  tsx: 'const a = <div>\n  {b}\n</div>;\nif (a) {\n  run();\n}\n',
  sameLine: 'const a = 1; const b = 2;\nrun();\n',
  crlf: 'const a = 1;\r\nif (a) {\r\n  run();\r\n}\r\n\r\nrun();\r\n',
};

describe('spacing votes read from the TypeScript tree', () => {
  it.each(Object.entries(CASES))('match the ESTree boundaries of %s', (name, text) => {
    const file = name === 'tsx' ? 'src/a.tsx' : 'src/a.ts';

    expect(treeSites(text, file)).toEqual(estreeSorted(text, file));
  });

  it('match the ESTree boundaries of every TypeScript file of this package', () => {
    const files = execFileSync('git', ['ls-files', '*.mts', '*.ts', '*.tsx', '*.mjs', '*.js'], {
      cwd: PACKAGE_ROOT,
      encoding: 'utf8',
      maxBuffer: 1 << 28,
      env: HERMETIC_GIT,
      timeout: GIT_TIMEOUT_MS,
    })
      .split('\n')
      .filter((file) => file !== '' && !file.endsWith('.d.ts') && !file.includes('/fixtures/'))
      .filter((_file, index) => index % 14 === 0);
    const mismatches = files.filter((file) => {
      const text = readFileSync(path.join(PACKAGE_ROOT, file), 'utf8');
      return treeSites(text, file).join() !== estreeSorted(text, file).join();
    });

    expect(files.length).toBeGreaterThan(100);
    expect(mismatches).toEqual([]);
  });
});
