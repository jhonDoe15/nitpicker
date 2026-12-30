import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it, onTestFinished } from 'vitest';
import { writeProjectFiles } from '../../test-support/temporary-projects.mts';
import { engineEnvironment } from '../../../../../shared/engine/engine-environment.config.mts';
import { withoutRowShapes } from './row-shapes.mts';

const NAMES = Array.from({ length: 20 }, (_, index) => `n${String(index)}`);

function table(source: string, names: readonly string[]): string {
  const rows = names.map(
    (name) => `  { name: '${name}', code: \`\${${source}} ${name}()\`, errors: found('${name}') },`,
  );
  return `run([\n${rows.join('\n')}\n]);\n`;
}

function steps(name: string): string {
  const lines = NAMES.map((_, index) => `  ${name} = next(${name}, ${String(index)});`);
  return `run([{ go: (${name}) => {\n${lines.join('\n')}\n} }]);\n`;
}

function isRowShape(first: string, second: string): boolean {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-rows-'));
  onTestFinished(() => {
    rmSync(root, { recursive: true, force: true });
  });
  writeProjectFiles(root, { 'a.ts': first, 'b.ts': second });
  const clone = {
    first: { file: 'a.ts', line: 1 },
    second: { file: 'b.ts', line: 1 },
    lines: first.split('\n').length - 1,
  };
  return (
    withoutRowShapes([clone], { projectRoot: root, environment: engineEnvironment() }).length === 0
  );
}

describe('withoutRowShapes', () => {
  const other = NAMES.map((name) => `other-${name}`);

  it('finds two tables whose rows are all different', () => {
    expect(isRowShape(table('head', NAMES), table('top', other))).toBe(true);
  });

  it('finds two tables that share fewer rows in a row than a copy needs', () => {
    const mixed = [...NAMES.slice(0, 3), ...other.slice(3)];

    expect(isRowShape(table('head', NAMES), table('head', mixed))).toBe(true);
  });

  it('leaves out two tables that share rows', () => {
    const mixed = [...other.slice(0, 10), ...NAMES.slice(10, 15), ...other.slice(15)];

    expect(isRowShape(table('head', NAMES), table('head', mixed))).toBe(false);
  });

  it('leaves out rows whose functions repeat with other names', () => {
    expect(isRowShape(steps('left'), steps('right'))).toBe(false);
  });

  it('leaves out tables below a long repeated setup', () => {
    const setup = (name: string): string =>
      NAMES.map((_, index) => `const ${name}${String(index)} = ${name}(1, 2);`).join('\n');

    expect(
      isRowShape(
        `${setup('left')}\n${table('head', NAMES)}`,
        `${setup('right')}\n${table('top', other)}`,
      ),
    ).toBe(false);
  });

  it('leaves out files that are gone', () => {
    const gone = { file: 'gone.ts', line: 1 };

    const clone = { first: gone, second: gone, lines: 1 };

    expect(
      withoutRowShapes([clone], { projectRoot: tmpdir(), environment: engineEnvironment() }),
    ).toEqual([clone]);
  });
});
