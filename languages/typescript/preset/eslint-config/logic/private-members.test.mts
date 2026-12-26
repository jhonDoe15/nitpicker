import { rmSync } from 'node:fs';
import path from 'node:path';
import { ESLint } from 'eslint';
import { afterAll, describe, expect, it } from 'vitest';
import { normalizeEslintResults } from '../../../adapters/eslint/normalize.mts';
import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import {
  createProject,
  lintProject,
} from '../../../adapters/oxlint/test-support/oxlint-project.mts';
import { linterConfigs } from '../typed/config-types.mts';
import { logicConfigFor } from './logic-rules.mts';
import { lintTextOnEngine } from '../../eslint-plugin/test-support/engine-cases/asked/asked-lint.mts';

const PATTERNS = ['src/**/*.ts'];
const FILE = 'src/shop.ts';
const RULES = JSON.stringify(checkoutModuleUrl(new URL('./logic-rules.mjs', import.meta.url)).href);
const CONFIG = `import { logicConfigFor } from ${RULES};

const parserOptions = { project: './tsconfig.json', tsconfigRootDir: import.meta.dirname };
export default logicConfigFor(['src/**/*.ts'], parserOptions);
`;
const TSCONFIG = JSON.stringify({
  compilerOptions: {
    noEmit: true,
    types: [],
    lib: ['es2023'],
    strict: true,
    target: 'es2023',
    module: 'nodenext',
  },
  include: ['src'],
});

const REPORTED = `export class Basket {
  #hash = 1; // reported
  private field = 1; // reported
  private readonly unit = 'kg'; // reported
  private static shared = 1; // reported
  private written = 1; // reported
  private counted = 1; // reported
  private helper(): number { return 1; } // reported
  private get first(): number { return 1; } // reported
  private set last(value: number) { this.items = [value]; } // reported
  private items: number[] = [];
  constructor(
    private readonly retries: number, // reported
    private readonly limit: number,
  ) {}
  size(): number {
    this.written = this.limit;
    this.counted += 1;
    return this.items.length;
  }
}
`;

const SILENT = `export class Shelf {
  #hash = 1;
  private read = 1;
  private static shared = 1;
  private taken = 1;
  private other = 1;
  private passed = (): number => 1;
  protected open = 1;
  public wide = 1;
  plain = 1;
  constructor(private readonly limit: number) {}
  private helper(): number { return this.read; }
  private get first(): number { return this.#hash; }
  static total(): number { return Shelf.shared; }
  size(shelf: Shelf): number {
    const { taken } = this;
    return [taken, shelf.other, this.first, this.helper(), this.limit].map(this.passed).length;
  }
}
export class Outer {
  private inner = 1;
  build(): () => number {
    const self = this;
    return () => self.inner;
  }
}
`;

const roots: string[] = [];

afterAll(() => {
  for (const root of roots) rmSync(root, { recursive: true, force: true });
});

function projectOf(source: string): string {
  const files = { 'policy.mjs': CONFIG, 'tsconfig.json': TSCONFIG, [FILE]: source };
  const root = createProject('nitpicker-private-members-', files);
  roots.push(root);
  return root;
}

function linesIn(root: string, results: unknown): number[] {
  return normalizeEslintResults({ value: results, projectRoot: root, analyzerName: 'eslint-lint' })
    .filter(({ rule }) => rule.endsWith('no-unused-private-class-members'))
    .map(({ location }) => location?.line ?? 0)
    .toSorted((left, right) => left - right);
}

async function byTheOriginal(source: string): Promise<number[]> {
  const root = projectOf(source);
  const eslint = new ESLint({
    cwd: root,
    overrideConfigFile: true,
    overrideConfig: linterConfigs(
      logicConfigFor(PATTERNS, { project: './tsconfig.json', tsconfigRootDir: root }),
    ),
  });
  const filename = path.join(root, FILE);
  const messages = await lintTextOnEngine(eslint, { cwd: root, code: source, filename });
  return linesIn(root, [{ filePath: filename, messages }]);
}

async function byARun(source: string): Promise<number[]> {
  const root = projectOf(source);
  const results = await lintProject({
    root,
    patterns: PATTERNS,
    projectConfigName: undefined,
    runEslintCli: () => Promise.resolve([]),
  });
  return linesIn(root, results);
}

const MARKED = REPORTED.split('\n').flatMap((line, index) =>
  line.endsWith('// reported') ? [index + 1] : [],
);

describe.each([
  ['the original rule', byTheOriginal],
  ['a run of the preset', byARun],
])('class members that only the class can read, by %s', (_name, linesOf) => {
  it('are reported when nothing reads them, with # and with private', async () => {
    expect(await linesOf(REPORTED)).toEqual(MARKED);
  });

  it('are left alone when the class reads them in any way', async () => {
    expect(await linesOf(SILENT)).toEqual([]);
  });
});
