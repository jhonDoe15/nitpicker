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

const effects = [
  "import { useEffect } from 'react';",
  'declare const target: HTMLElement;',
  'export function Watch({ onChange }: { onChange: () => void }) {',
  '  useEffect(() => {',
  "    window.addEventListener('resize', onChange);",
  "    target.addEventListener('click', () => {});",
  '    const tick = setInterval(onChange, 1000);',
  '    setTimeout(onChange, 10);',
  '    const sized = new ResizeObserver(onChange);',
  '    sized.observe(target);',
  '    const seen = new IntersectionObserver(onChange);',
  '    seen.observe(target);',
  '    return () => {',
  '      clearTimeout(tick);',
  '    };',
  '  }, [onChange]);',
  '  return null;',
  '}',
].join('\n');

const root = createProject('nitpicker-oxlint-react-web-api-engine-', {
  'policy.mjs': policy,
  'package.json': JSON.stringify({ name: 'app', dependencies: { react: '19.0.0' } }),
  'tsconfig.json': JSON.stringify({
    compilerOptions: { types: [], lib: ['ES2022', 'DOM'], jsx: 'react-jsx' },
  }),
  'src/effects.tsx': effects,
});

const stub = writeStubEngine(root, [
  [
    'src/effects.tsx',
    'react-web-api/no-leaked-timeout',
    8,
    5,
    'reported by the stub engine',
    8,
    29,
  ],
]);

removedAfterAll(root);

function reported(engine: string): Promise<string[]> {
  return reportedLines(
    { root, patterns: ['src/**/*.tsx'], engine, environment: process.env },
    (file, { ruleId, line, column, endLine, endColumn, message }) =>
      ruleId?.startsWith('react-web-api/') === true
        ? [file, line, column, endLine, endColumn, ruleId, message].join(' | ')
        : undefined,
  );
}

describe('react-web-api rules handed to the engine', () => {
  it.skipIf(process.platform === 'win32')(
    'reports what the engine found, with the hint',
    async () => {
      const timeouts = (await reported(stub)).filter((line) => line.includes('no-leaked-timeout'));

      expect(timeouts).toEqual([
        'effects.tsx | 8 | 5 | 8 | 29 | react-web-api/no-leaked-timeout | reported by the stub engine.' +
          ' Keep the id and `return () => { clearTimeout(id); }` from the effect.',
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
        'react-web-api/no-leaked-event-listener',
        'react-web-api/no-leaked-intersection-observer',
        'react-web-api/no-leaked-interval',
        'react-web-api/no-leaked-resize-observer',
        'react-web-api/no-leaked-timeout',
      ]);
    },
  );
});
