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

const legacy = [
  "import { Component, createContext, createRef, forwardRef, lazy } from 'react';",
  'const ThemeContext = createContext({});',
  'export class Old extends Component {',
  '  render() {',
  '    return null;',
  '  }',
  '}',
  'export const Field = forwardRef<HTMLInputElement>((props, ref) => <input ref={ref} />);',
  'export function Shell({ style = {}, items = [] }: { style?: object; items?: string[] }) {',
  '  const ref = createRef();',
  '  const Page = lazy(() => import("./page"));',
  '  const Row = () => <li />;',
  '  return (',
  '    <ThemeContext.Provider value={{ style }}>',
  '      <ThemeContext value={() => items}>',
  '        <a href="javascript:void(0)">x</a>',
  '        <Row key="a" />',
  '        <Row key="a" />',
  '        <Page ref={ref} />',
  '      </ThemeContext>',
  '    </ThemeContext.Provider>',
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
  'src/legacy.tsx': legacy,
});

const before19 = createProject('nitpicker-oxlint-react-x-engine-18-', {
  'policy.mjs': policy,
  'package.json': JSON.stringify({ name: 'app', dependencies: { react: '18.3.1' } }),
  'tsconfig.json': JSON.stringify({
    compilerOptions: { types: [], lib: ['ES2022'], jsx: 'react-jsx' },
  }),
  'src/legacy.tsx': legacy,
});

const stub = writeStubEngine(root, [
  ['src/list.tsx', 'react-dom/no-missing-button-type', 2, 1, 'reported by the stub engine', 2, 5],
]);

removedAfterAll(root);
removedAfterAll(before19);

function reported(engine: string, project = root): Promise<string[]> {
  return reportedLines(
    { root: project, patterns: ['src/**/*.tsx'], engine, environment: process.env },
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
        'react-dom/no-script-url',
        'react-dom/no-unsafe-target-blank',
        'react-x/immutability',
        'react-x/no-array-index-key',
        'react-x/no-class-component',
        'react-x/no-context-provider',
        'react-x/no-create-ref',
        'react-x/no-duplicate-key',
        'react-x/no-forward-ref',
        'react-x/no-missing-key',
        'react-x/no-nested-component-definitions',
        'react-x/no-nested-lazy-component-declarations',
        'react-x/no-unstable-context-value',
        'react-x/no-unstable-default-props',
        'react-x/purity',
        'react-x/refs',
        'react-x/set-state-in-render',
        'react-x/static-components',
      ]);
    },
  );

  it.skipIf(findEngine(process.env) === undefined)(
    'keeps the React 18 answers: providers named as contexts and the upgrade notes',
    async () => {
      const [fromEngine, fromRules] = await Promise.all([
        reported(String(findEngine(process.env)), before19),
        reported('off', before19),
      ]);
      const contextValues = fromEngine.filter((line) => line.includes('no-unstable-context-value'));

      expect(fromEngine).toEqual(fromRules);
      expect(contextValues.map((line) => line.split(' | ')[1])).toEqual(['14']);
      expect(fromEngine.some((line) => line.includes('Applies when you upgrade react to 19'))).toBe(
        true,
      );
    },
  );
});
