import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import { cruiseWithConfig, outputText } from '../test-support/strict-cruise.mts';
import config from '../fixtures/dependency-cruiser.fixture.config.mjs';

const created: string[] = [];

afterEach(() => {
  for (const directory of created.splice(0)) {
    rmSync(directory, { recursive: true, force: true });
  }
});

function project(files: Readonly<Record<string, string>>): string {
  const directory = mkdtempSync(path.join(tmpdir(), 'production-cycles-'));
  created.push(directory);
  for (const [name, content] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(directory, name)), { recursive: true });
    writeFileSync(path.join(directory, name), content);
  }
  return directory;
}

async function cycles(files: Readonly<Record<string, string>>): Promise<string[]> {
  const cycleRule = config.forbidden.filter(({ name }) => name === 'no-production-cycles');
  const result = await cruiseWithConfig(
    { ...config, forbidden: cycleRule },
    { baseDir: project(files), paths: ['src'], outputType: 'json' },
  );
  return listOf(fieldOf(fieldOf(parseJson(outputText(result)), 'summary'), 'violations')).map(
    (violation) => `${textOf(fieldOf(violation, 'from'))} -> ${textOf(fieldOf(violation, 'to'))}`,
  );
}

describe('no-production-cycles', () => {
  it('does not report a cycle that only type imports close', async () => {
    expect(
      await cycles({
        'src/a.ts': "import type { B } from './b';\nexport interface A { b?: B }\n",
        'src/b.ts': "import { A } from './a';\nexport interface B { a?: A }\n",
        'src/c.ts': "import { type D } from './d';\nexport const c = 1;\nexport type C = D;\n",
        'src/d.ts': "import { c } from './c';\nexport type D = typeof c;\n",
      }),
    ).toEqual([]);
  });

  it('still reports a cycle of value imports', async () => {
    expect(
      await cycles({
        'src/a.ts': "import { b } from './b';\nexport const a = () => b;\n",
        'src/b.ts': "import { a } from './a';\nexport const b = () => a;\n",
      }),
    ).toEqual(['src/a.ts -> src/b.ts']);
  });

  it('reports a value cycle that also has a type-only way back', async () => {
    expect(
      await cycles({
        'src/a.ts': "import { b } from './b';\nexport const a = () => b;\nexport type A = 1;\n",
        'src/b.ts':
          "import type { A } from './a';\nimport { c } from './c';\nexport const b = (x: A) => [x, c];\n",
        'src/c.ts': "import { a } from './a';\nexport const c = () => a;\n",
      }),
    ).toEqual(['src/b.ts -> src/c.ts']);
  });
});
