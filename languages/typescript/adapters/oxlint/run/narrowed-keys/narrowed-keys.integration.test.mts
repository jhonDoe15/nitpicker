import { existsSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { HEAD_POLICY_ENV } from '../../../../../../shared/head-policy.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { spawnJsonAsync, tsgolintBinary } from '../../oxlint-process.mts';
import { removedAfterAll, writeFailingStubEngine } from '../../test-support/engine-stub.mts';
import { createProject, lintProject, presetModule } from '../../test-support/oxlint-project.mts';

function policyWith(...entries: readonly string[]): string {
  return [
    `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
    `import { nitpickerRules } from ${presetModule('eslint-plugin/index.mjs')};`,
    'export default [',
    '  {',
    "    files: ['src/**/*.ts'],",
    '    languageOptions: {',
    '      parser: tseslint.parser,',
    "      parserOptions: { project: './tsconfig.json', tsconfigRootDir: import.meta.dirname },",
    '    },',
    "    plugins: { nitpicker: nitpickerRules, '@typescript-eslint': tseslint.plugin },",
    '    rules: {',
    "      '@typescript-eslint/no-deprecated': 'error',",
    '    },',
    '  },',
    ...entries,
    '];',
  ].join('\n');
}

const source = [
  'type EnumMember = {',
  "  type: 'enum';",
  '  /** @deprecated always false */',
  '  computed: boolean;',
  '};',
  "type Member = { type: 'member'; computed: boolean };",
  'declare function use(node: Member | EnumMember): void;',
  "use({ type: 'member', computed: true });",
  "use({ type: 'enum', computed: true });",
].join('\n');

const files = {
  'package.json': JSON.stringify({ name: 'app' }),
  'tsconfig.json': JSON.stringify({
    compilerOptions: { strict: true, types: [], lib: ['ES2022'] },
    include: ['src/**/*.ts'],
  }),
  'src/keys.ts': source,
  'src/domain/keys.ts': `\uFEFF${source}`,
};
const typedRoot = createProject('nitpicker-narrowed-keys-typed-', {
  ...files,
  'policy.mjs': policyWith(
    "  { files: ['src/domain/**'], rules: { 'nitpicker/no-mutating-method-in-domain': 'error' } },",
  ),
});
const untypedRoot = createProject('nitpicker-narrowed-keys-untyped-', {
  ...files,
  'policy.mjs': policyWith(),
});
const { 'tsconfig.json': _tsconfig, ...filesAlone } = files;
const configlessRoot = createProject('nitpicker-narrowed-keys-configless-', {
  ...filesAlone,
  'policy.mjs': policyWith(),
});
const refusedRoot = createProject('nitpicker-narrowed-keys-refused-', {
  ...files,
  'tsconfig.json': JSON.stringify({
    compilerOptions: { module: 'amd', outFile: 'all.js', types: [], lib: ['ES2022'] },
    include: ['src/**/*.ts'],
  }),
  'policy.mjs': policyWith(),
});
removedAfterAll(configlessRoot);
removedAfterAll(refusedRoot);
removedAfterAll(typedRoot);
removedAfterAll(untypedRoot);

const failingEngine =
  process.platform === 'win32' ? '/bin/false' : writeFailingStubEngine(untypedRoot);

async function lintersAndPlaces(root: string, engine: Environment = {}) {
  const linters = new Set<string>();
  const results = await lintProject({
    root,
    patterns: ['src/**/*.ts'],
    projectConfigName: existsSync(path.join(root, 'tsconfig.json')) ? 'tsconfig.json' : undefined,
    environment: { ...process.env, [HEAD_POLICY_ENV]: undefined, ...engine },
    spawnReport(command, options) {
      linters.add(path.basename(options.env?.['OXLINT_TSGOLINT_PATH'] ?? 'none'));
      return spawnJsonAsync(command, options);
    },
  });
  const places = results.flatMap(({ filePath, messages }) =>
    messages.map(({ ruleId, line, column }) =>
      [path.relative(root, filePath), line, column, ruleId].join(' | '),
    ),
  );
  return {
    linters: [...linters].filter((linter) => linter !== 'none'),
    places: places.toSorted((left, right) => left.localeCompare(right)),
  };
}

const RIGHT_PLACES = [
  'src/domain/keys.ts | 9 | 21 | @typescript-eslint/no-deprecated',
  'src/keys.ts | 9 | 21 | @typescript-eslint/no-deprecated',
];

describe.skipIf(process.platform === 'win32')('no-deprecated by default', () => {
  it.skipIf(findEngine(process.env) === undefined).each([
    ['next to a typed rule of the engine', typedRoot],
    ['without a typed rule of the engine', untypedRoot],
  ])('reports a key only on the union member that deprecates it, %s', async (_case, root) => {
    expect(await lintersAndPlaces(root)).toEqual({ linters: [], places: RIGHT_PLACES });
  });

  it.each([
    ['the engine is missing', untypedRoot, { NITPICKER_ENGINE: 'off' }],
    ['the engine fails', untypedRoot, { NITPICKER_ENGINE: failingEngine }],
    ['the project has no tsconfig', configlessRoot, {}],
    ['the compiler does not open the project', refusedRoot, {}],
  ])('runs in tsgolint, which does not report such keys, when %s', async (_case, root, engine) => {
    expect(await lintersAndPlaces(root, engine)).toEqual({
      linters: [path.basename(tsgolintBinary())],
      places: RIGHT_PLACES,
    });
  });
});
