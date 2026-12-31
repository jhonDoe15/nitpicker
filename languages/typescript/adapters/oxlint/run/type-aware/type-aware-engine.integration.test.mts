import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { HEAD_POLICY_ENV } from '../../../../../../shared/head-policy.mts';
import { spawnJsonAsync } from '../../oxlint-process.mts';
import { removedAfterAll } from '../../test-support/engine-stub.mts';
import { createProject, lintProject } from '../../test-support/oxlint-project.mts';

const POLICY = `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};

export default [
  {
    files: ['**/*.ts'],
    languageOptions: { parser: tseslint.parser },
    plugins: { '@typescript-eslint': tseslint.plugin },
    rules: {
      '@typescript-eslint/await-thenable': 'error',
      '@typescript-eslint/no-deprecated': 'error',
      '@typescript-eslint/no-floating-promises': 'error',
      '@typescript-eslint/no-unnecessary-condition': 'error',
      '@typescript-eslint/no-unnecessary-type-assertion': 'error',
      '@typescript-eslint/no-unsafe-argument': 'error',
      '@typescript-eslint/no-unsafe-assignment': 'error',
      '@typescript-eslint/no-unsafe-member-access': 'error',
      '@typescript-eslint/restrict-template-expressions': ['error', { allowNumber: false }],
      'no-debugger': 'error',
    },
  },
  { files: ['src/loose.ts'], rules: { '@typescript-eslint/no-unsafe-assignment': 'off' } },
];
`;

const LOAD = 'declare function load(): Promise<number>;\n';
const FLOATING = '@typescript-eslint/no-floating-promises';
const LOOSE = `declare const loose: any;
export const read = loose.first.second;
export const text = \`é \${1} \${loose}\`;
declare function load(): Promise<number>;
load();
[load(), load()];
export async function wait(items: number[]) {
  await items;
  if (items) load();
  return Number(...[loose]);
}
`;

const DIRECTIVES = `declare function load(): Promise<number>;
// eslint-disable-next-line @typescript-eslint/no-floating-promises
load();
load(); // eslint-disable-line @typescript-eslint/no-floating-promises
/* eslint-disable @typescript-eslint/await-thenable */
export async function wait(items: number[]) {
  // eslint-disable-next-line @typescript-eslint/no-unnecessary-condition
  await items;
  // eslint-disable-next-line
  load();
}
/* eslint-enable @typescript-eslint/await-thenable */
const value: string | { /** @deprecated */ old: number } = { old: 1 };
export const taken = value as { old: number };
`;

const root = createProject('nitpicker-type-aware-engine-', {
  'policy.mjs': POLICY,
  'nitpicker-policy.json': JSON.stringify({ tools: { eslint: { typedLinter: 'tsrs' } } }),
  'tsconfig.json': JSON.stringify({
    compilerOptions: { strict: true, types: [], lib: ['ES2022'], target: 'ES2022' },
    include: ['src', 'partly'],
  }),
  'partly/typed.ts': `${LOAD}load(); // eslint-disable-line no-debugger, ${FLOATING}\n`,
  'partly/plain.ts': `${LOAD}debugger; // eslint-disable-line no-debugger, ${FLOATING}\n`,
  'partly/unused.ts': `${LOAD}await load(); // eslint-disable-line no-debugger, ${FLOATING}
debugger; load(); // eslint-disable-line no-debugger, ${FLOATING}
debugger; load(); // eslint-disable-line no-eval, no-debugger, ${FLOATING}
`,
  'src/loose.ts': LOOSE,
  'src/marked.ts': `\uFEFF${LOOSE}`,
  'src/directives.ts': DIRECTIVES,
  'outside/unlisted.ts': 'declare function load(): Promise<number>;\nload();\n',
});
removedAfterAll(root);

async function linted(engine: string, patterns: readonly string[]) {
  const typeAwarePasses: (string | undefined)[][] = [];
  const results = await lintProject({
    root,
    patterns,
    projectConfigName: 'tsconfig.json',
    environment: {
      ...process.env,
      NITPICKER_ENGINE: engine,
      [HEAD_POLICY_ENV]: path.join(root, 'nitpicker-policy.json'),
    },
    spawnReport: (command, run) => {
      if (command.includes('--type-aware')) {
        typeAwarePasses.push(command.filter((part) => part.endsWith('.ts')));
      }
      return spawnJsonAsync(command, run);
    },
  });
  return { results, typeAwarePasses };
}

function messagesByFile(results: Awaited<ReturnType<typeof linted>>['results']) {
  return Object.fromEntries(
    results.map(({ filePath, messages }) => [
      path.relative(root, filePath),
      messages.map(({ message }) => message),
    ]),
  );
}

const engine = findEngine(process.env);

describe.skipIf(engine === undefined || process.platform === 'win32')(
  'type-aware rules answered by the engine',
  () => {
    it('report what the type-aware pass reports, without that pass', async () => {
      const [fromEngine, fromPass] = await Promise.all([
        linted(String(engine), ['src/**/*.ts']),
        linted('off', ['src/**/*.ts']),
      ]);

      expect(fromEngine.results).toEqual(fromPass.results);
      expect(fromEngine.results.flatMap(({ messages }) => messages)).toHaveLength(17);
      expect(fromEngine.typeAwarePasses).toEqual([]);
      expect(fromPass.typeAwarePasses).toHaveLength(1);
    });

    it('leave a file that the project does not list to the type-aware pass', async () => {
      const [fromEngine, fromPass] = await Promise.all([
        linted(String(engine), ['{src,outside}/**/*.ts']),
        linted('off', ['{src,outside}/**/*.ts']),
      ]);

      expect(fromEngine.results).toEqual(fromPass.results);
      expect(fromEngine.typeAwarePasses).toEqual([['outside/unlisted.ts']]);
    });

    it('leave a directive alone that also names a rule without findings, as two passes do', async () => {
      const [fromEngine, fromPass] = await Promise.all([
        linted(String(engine), ['partly/**/*.ts']),
        linted('off', ['partly/**/*.ts']),
      ]);

      expect(fromEngine.results).toEqual(fromPass.results);
      expect(messagesByFile(fromEngine.results)).toEqual({
        'partly/plain.ts': [],
        'partly/typed.ts': [],
        'partly/unused.ts': [
          'Unused eslint-disable directive (no problems were reported).',
          'Unused eslint-disable directive (no problems were reported from no-eval).',
        ],
      });
    });
  },
);
