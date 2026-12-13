import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { createProject, presetModule } from '../test-support/oxlint-project.mts';
import { removedAfterAll, reportedLines, writeStubEngine } from '../test-support/engine-stub.mts';

const policy = [
  `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
  `import { reactScopeConfigFor } from ${presetModule('eslint-config/react/react-scope.mjs')};`,
  `import { resolveLayout } from ${presetModule('layout.mjs')};`,
  'export default [',
  "  { files: ['**/*.{ts,tsx}'], languageOptions: { parser: tseslint.parser } },",
  '  ...(await reactScopeConfigFor(resolveLayout())),',
  '];',
].join('\n');

const profile = [
  "import { useEffect, useState } from 'react';",
  'export function Profile({ id }: { id: string }) {',
  '  if (!id) {',
  '    return null;',
  '  }',
  '  const [name, setName] = useState(id);',
  '  useEffect(() => {',
  '    setName(id);',
  '  }, []);',
  '  return <p>{name}</p>;',
  '}',
].join('\n');

const root = createProject('nitpicker-oxlint-react-hooks-engine-', {
  'policy.mjs': policy,
  'package.json': JSON.stringify({ name: 'app', dependencies: { react: '19.0.0' } }),
  'tsconfig.json': JSON.stringify({
    compilerOptions: { types: [], lib: ['ES2022', 'DOM'], jsx: 'react-jsx' },
  }),
  'src/profile.tsx': profile,
});

const stub = writeStubEngine(root, [
  ['src/profile.tsx', 'react-hooks/exhaustive-deps', 9, 6, 'reported by the stub engine', 9, 8],
]);

removedAfterAll(root);

function reported(engine: string): Promise<string[]> {
  return reportedLines(
    { root, patterns: ['src/**/*.tsx'], engine, environment: process.env },
    (file, { ruleId, line, column, endLine, endColumn, message }) =>
      ruleId?.startsWith('react-hooks/') === true
        ? [file, line, column, endLine, endColumn, ruleId, message].join(' | ')
        : undefined,
  );
}

describe('react-hooks rules handed to the engine', () => {
  it.skipIf(process.platform === 'win32')(
    'reports what the engine found, with the hint',
    async () => {
      const dependencies = (await reported(stub)).filter((line) =>
        line.includes('exhaustive-deps'),
      );

      expect(dependencies).toEqual([
        'profile.tsx | 9 | 6 | 9 | 8 | react-hooks/exhaustive-deps | reported by the stub engine.' +
          ' An exception fits only when a dependency is deliberately left out.',
      ]);
    },
  );

  it.skipIf(findEngine(process.env) === undefined)(
    'gets the same report, hints included, from the engine as from the rules themselves',
    async () => {
      const [fromEngine, fromRules] = await Promise.all([
        reported(String(findEngine(process.env))),
        reported('off'),
      ]);
      const rules = new Set(fromEngine.map((line) => line.split(' | ')[5]));

      expect(fromEngine).toEqual(fromRules);
      expect([...rules].sort()).toEqual([
        'react-hooks/exhaustive-deps',
        'react-hooks/rules-of-hooks',
      ]);
    },
  );
});
