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

const list = [
  'declare const items: string[];',
  'const tabs = [["Home", <p />]];',
  'export const List = () => (',
  '  <ul>',
  '    {items.map((item, index) => <li key={index}>{item}</li>)}',
  '    {items.map((item) => <li>{item}</li>)}',
  '    <button>save</button>',
  '    <a href="https://example.com" target="_blank">docs</a>',
  '    <div dangerouslySetInnerHTML={{ __html: items.join("") }} />',
  '    {tabs.length}',
  '  </ul>',
  ');',
].join('\n');

const render = [
  "import { memo, useRef, useState } from 'react';",
  'declare const Base: () => null;',
  'export function Panel({ items }: { items: string[] }) {',
  '  const [count, setCount] = useState(0);',
  '  const ref = useRef(0);',
  '  const Wrapped = memo(Base);',
  '  items.sort();',
  '  setCount(1);',
  '  return (',
  '    <div key={Math.random()}>',
  '      {Math.random()}',
  '      {ref.current}',
  '      {count}',
  '      <Wrapped />',
  '    </div>',
  '  );',
  '}',
].join('\n');

const root = createProject('nitpicker-oxlint-react-x-engine-', {
  'policy.mjs': policy,
  'package.json': JSON.stringify({ name: 'app', dependencies: { react: '19.0.0' } }),
  'tsconfig.json': JSON.stringify({
    compilerOptions: { types: [], lib: ['ES2022'], jsx: 'react-jsx' },
  }),
  'src/list.tsx': list,
  'src/render.tsx': render,
});

const stub = writeStubEngine(root, [
  ['src/list.tsx', 'react-dom/no-missing-button-type', 2, 1, 'reported by the stub engine', 2, 5],
]);

removedAfterAll(root);

function reported(engine: string): Promise<string[]> {
  return reportedLines(
    { root, patterns: ['src/**/*.tsx'], engine, environment: process.env },
    (file, { ruleId, line, column, endLine, endColumn, message }) =>
      ruleId?.startsWith('react-x/') === true || ruleId?.startsWith('react-dom/') === true
        ? [file, line, column, endLine, endColumn, ruleId, message].join(' | ')
        : undefined,
  );
}

describe('react-x and react-dom rules handed to the engine', () => {
  it.skipIf(process.platform === 'win32')(
    'reports what the engine found, with the hint',
    async () => {
      const buttons = (await reported(stub)).filter((line) =>
        line.includes('no-missing-button-type'),
      );

      expect(buttons).toEqual([
        'list.tsx | 2 | 1 | 2 | 5 | react-dom/no-missing-button-type | reported by the stub engine.' +
          ' Add `type="button"` (or `"submit"` for a form\'s submit button).',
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
        'react-dom/no-dangerously-set-innerhtml',
        'react-dom/no-missing-button-type',
        'react-dom/no-unsafe-target-blank',
        'react-x/immutability',
        'react-x/no-array-index-key',
        'react-x/no-missing-key',
        'react-x/purity',
        'react-x/refs',
        'react-x/set-state-in-render',
        'react-x/static-components',
      ]);
    },
  );
});
