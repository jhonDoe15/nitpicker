import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { isDeepStrictEqual } from 'node:util';
import { runInThisContext } from 'node:vm';

type Callable = (...values: readonly unknown[]) => unknown;

interface Library {
  module: string;
  function: string;
  since?: string;
}

interface Entry {
  parameters: string[];
  bodies: string[];
  libraries: Library[];
}

const CATALOGUE = new URL('../../../engine/src/stated/provided/catalogue.json', import.meta.url);
const OLDEST = '4.0.0';
const BUNDLER_ONLY = 'lodash-es';
const { script } = JSON.parse(readFileSync(CATALOGUE, 'utf8')) as { script: Entry[] };

const texts = Array.from({ length: 0x1_00_00 }, (_, code) => String.fromCodePoint(code));
const mixed = ['', texts.slice(0, 256).join(''), '$1 $& $$', '&amp;&lt;', String.raw`a\]b`];
const chunkInputs = Array.from({ length: 12 }, (_, length) =>
  [1, 2, 3, 5, 11, 100].map((size) => [Array.from({ length }, (_item, at) => at), size]),
).flat();
const textInputs = [...texts, ...mixed].map((text) => [text]);

function installed(folder: string, library: Library): Callable {
  const load = createRequire(path.join(folder, 'package.json'));
  const loaded = load(library.module) as Callable & Record<string, Callable>;
  return library.function === 'default' ? loaded : loaded[library.function]!;
}

let differences = 0;
for (const entry of script) {
  const inputs = entry.parameters.includes('size') ? chunkInputs : textInputs;
  for (const library of entry.libraries.filter(({ module }) => module !== BUNDLER_ONLY)) {
    const version = library.since ?? OLDEST;
    const folder = mkdtempSync(path.join(tmpdir(), 'script-bodies-'));
    try {
      writeFileSync(path.join(folder, 'package.json'), '{}');
      execFileSync(
        'npm',
        ['install', '--ignore-scripts', '--silent', `${library.module}@${version}`],
        {
          cwd: folder,
          stdio: 'inherit',
        },
      );
      const provided = installed(folder, library);
      for (const body of entry.bodies) {
        const written = runInThisContext(body) as Callable;
        const wrong = inputs.filter(
          (values) => !isDeepStrictEqual(written(...values), provided(...values)),
        ).length;
        differences += wrong;
        console.log(
          `${library.module}@${version}: ${inputs.length} inputs, ${wrong} differences: ${body}`,
        );
      }
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  }
}
process.exitCode = differences === 0 ? 0 : 1;
