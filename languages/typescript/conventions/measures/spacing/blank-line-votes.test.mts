import { describe, expect, it, vi } from 'vitest';
import { blankLineVotes } from './blank-line-votes.mts';

const parsing = vi.hoisted(() => {
  const state: { withoutComments: boolean } = { withoutComments: false };
  return state;
});

vi.mock('../parsing/estree-program.mts', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../parsing/estree-program.mts')>();
  return {
    ...actual,
    parseProgram: (text: string, file: string) => {
      const parsed = actual.parseProgram(text, file);
      return parsing.withoutComments && parsed.ast !== undefined
        ? { ...parsed, ast: { ...parsed.ast, comments: undefined } }
        : parsed;
    },
  };
});

const GUARD = ['if (a) {', '  run(a);', '}'];

function statements(padded: boolean): string {
  const gap = padded ? [''] : [];
  return ['const a = read();', ...gap, ...GUARD, ...gap, ...GUARD, ...gap, ...GUARD].join('\n');
}

const HOSTS: Record<string, (body: string) => string> = {
  'a function body': (body) => `function f() {\n${body}\n}\n`,
  'a static block': (body) => `class A {\n  static {\n${body}\n  }\n}\n`,
  'a switch case': (body) => `switch (x) {\n  case 1:\n${body}\n}\n`,
};

describe('blankLineVotes', () => {
  it.each(Object.entries(HOSTS))('reads the statements of %s', (_, host) => {
    expect(blankLineVotes(host(statements(true)), 'src/a.ts')).toEqual(['padded']);
    expect(blankLineVotes(host(statements(false)), 'src/a.ts')).toEqual(['compact']);
  });

  it('reads the statements at the top of a file', () => {
    expect(blankLineVotes(`${statements(true)}\n`, 'src/a.ts')).toEqual(['padded']);
    expect(blankLineVotes(`${statements(false)}\n`, 'src/a.ts')).toEqual(['compact']);
  });

  it('casts no vote for a declaration file, code that does not parse or too few boundaries', () => {
    expect(blankLineVotes(statements(true), 'src/a.d.ts')).toEqual([]);
    expect(blankLineVotes('const = ;', 'src/a.ts')).toEqual([]);
    expect(blankLineVotes('const a = read();\nrun(a);\n', 'src/a.ts')).toEqual([]);
  });

  it('reads a program that carries no comment list as one without comments', () => {
    parsing.withoutComments = true;

    expect(blankLineVotes(`${statements(true)}\n`, 'src/a.ts')).toEqual(['padded']);
    parsing.withoutComments = false;
  });
});
