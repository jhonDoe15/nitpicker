import { describe, expect, it } from 'vitest';
import { parsedSource } from '../typescript-syntax.mts';
import { spacingVotes } from './syntax-votes.mts';

function votesIn(text: string, file: string): string[] {
  const { ts, source } = parsedSource(text, file);
  return spacingVotes(ts, source, text.split(/\r?\n/u)).map(
    ({ boundary, blank }) => `${boundary}${blank ? ' with a blank line' : ''}`,
  );
}

const CASES: Record<string, { readonly text: string; readonly votes: readonly string[] }> = {
  imports: {
    text: "import a from 'a';\nimport b from 'b';\nconst c = 1;\n\nexport { c };\n",
    votes: ['afterImports', 'declaration with a blank line'],
  },
  overloads: {
    text: 'export function f(a: string): void;\nexport function f(a: number): void;\nexport function f(a: unknown): void {\n  run(a);\n}\nfunction g(): void;\nfunction h(): void {\n}\n',
    votes: ['declaration', 'declaration'],
  },
  nestedOverloads: {
    text: 'namespace N {\n  function f(a: string): void;\n  function f(a: unknown): void {\n    run(a);\n  }\n}\n',
    votes: [],
  },
  nestedBindings: {
    text: 'function f() {\n  const a = {\n    b: 1,\n  };\n  run(a);\n}\n',
    votes: ['multilineBinding'],
  },
  commented: {
    text: '// one\nconst a = 1;\n// two\nconst b = 2;\n\n/* c */\ntype T = string;\ntype U = T;\n',
    votes: ['declaration', 'declaration with a blank line'],
  },
  blocks: {
    text: 'class A {\n  static {\n    run();\n    if (a) {\n      b();\n    }\n    return;\n  }\n}\nenum E {\n  A,\n}\nnamespace N {\n  const x = 1;\n  if (x) {}\n  while (x) {}\n}\ninterface I {\n  a: string;\n}\ndeclare module "m";\n',
    votes: [
      'declaration',
      'declaration',
      'declaration',
      'declaration',
      'controlFlow',
      'controlFlow',
    ],
  },
  flow: {
    text: 'if (a) b();\nif (c) d();\nfor (const x of y) {\n  run(x);\n}\nswitch (z) {\n  case 1:\n    run();\n    break;\n  default:\n    stop();\n    return;\n}\ntry {\n  a();\n} catch {\n  b();\n} finally {\n  c();\n}\ndo {\n  a();\n} while (b);\nlabel: for (;;) {}\n',
    votes: ['controlFlow', 'controlFlow', 'controlFlow', 'afterBlock', 'controlFlow'],
  },
  bindings: {
    text: 'const a = {\n  b: 1,\n};\nlet c = 2;\nexport const d = [\n  1,\n];\nexport default class {\n}\nexport default function () {\n}\n',
    votes: ['declaration', 'declaration', 'declaration', 'declaration'],
  },
  exports: {
    text: "export * from 'a';\nexport { b };\nexport = c;\nimport d = require('d');\nexport import e = f.g;\n@dec\nclass H {\n}\nexport default 1;\n",
    votes: ['declaration', 'declaration'],
  },
  tsx: {
    text: 'const a = <div>\n  {b}\n</div>;\nif (a) {\n  run();\n}\n',
    votes: ['declaration'],
  },
  sameLine: {
    text: 'const a = 1; const b = 2;\nrun();\n',
    votes: ['declaration'],
  },
  crlf: {
    text: 'const a = 1;\r\nif (a) {\r\n  run();\r\n}\r\n\r\nrun();\r\n',
    votes: ['declaration', 'afterBlock with a blank line'],
  },
};

describe('spacing votes read from the TypeScript tree', () => {
  it.each(Object.entries(CASES))('are the boundaries of %s', (name, { text, votes }) => {
    expect(votesIn(text, name === 'tsx' ? 'src/a.tsx' : 'src/a.ts')).toEqual(votes);
  });
});
