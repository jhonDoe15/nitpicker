import { describe, expect, it } from 'vitest';
import { evidenceIn } from '../test-support/evidence-in.mts';
import { startEngineEvidence } from './engine-evidence.mts';

const READ = 'export const rows = await prisma.user.findMany({ where: { deletedAt: null } });\n';
const GUARD = ['if (a) {', '  run(a);', '}'];

function statements(padded: boolean): string {
  const gap = padded ? [''] : [];
  return ['const a = read();', ...gap, ...GUARD, ...gap, ...GUARD, ...gap, ...GUARD].join('\n');
}

const HOSTS: Record<string, (body: string) => string> = {
  'a file': (body) => `${body}\n`,
  'a function body': (body) => `function f() {\n${body}\n}\n`,
  'a static block': (body) => `class A {\n  static {\n${body}\n  }\n}\n`,
  'a switch case': (body) => `switch (x) {\n  case 1:\n${body}\n}\n`,
};

describe('the evidence the engine reads for conventions', () => {
  it('answers each file in the order asked, and only what was asked of it', () => {
    const helper = "it('a', () => {\n  checkRow(1);\n});\n";

    expect(
      startEngineEvidence([
        { file: 'src/a.ts', text: READ, measures: ['table-reads'] },
        { file: 'src/broken.ts', text: 'const = ;', measures: ['table-reads', 'blank-lines'] },
        { file: 'src/a.test.ts', text: helper, measures: ['assertion-helpers', 'blank-lines'] },
      ])().map((found) => Object.entries(found).filter(([, evidence]) => evidence.length > 0)),
    ).toEqual([
      [['table-reads', ['read:user#1', 'guard:user:col:deletedAt#1']]],
      [],
      [['assertion-helpers', ['use:checkRow']]],
    ]);
  });

  it('counts the reads of a table up to a limit', () => {
    const rows = Array.from({ length: 41 }, (_, index) =>
      READ.replace('rows', `rows${String(index)}`),
    );
    const reads = evidenceIn('table-reads', rows.join(''), 'a.ts');

    expect(reads.filter((entry) => entry.startsWith('read:'))).toHaveLength(40);
  });

  it.each(Object.entries(HOSTS))('reads the spacing of the statements of %s', (_, host) => {
    expect(evidenceIn('blank-lines', host(statements(true)), 'src/a.ts')).toEqual(['padded']);
    expect(evidenceIn('blank-lines', host(statements(false)), 'src/a.ts')).toEqual(['compact']);
  });
});
