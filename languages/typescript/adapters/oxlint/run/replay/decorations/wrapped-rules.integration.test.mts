import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../../shared/engine/engine-binary.mts';
import { spawnJsonAsync } from '../../../oxlint-process.mts';
import { fieldOf } from '../../../../../../../shared/values/readers.mts';
import { createProject, lintProject, presetModule } from '../../../test-support/oxlint-project.mts';
import { removedAfterAll, reportedLines } from '../../../test-support/engine-stub.mts';
import { upgradeNote } from '../../../../../preset/dependency-versions/upgrade-note.mts';
import {
  exemptHookCases,
  keptHookCases,
} from '../../../../../preset/eslint-config/react/rules/filters/hooks/test-support/hook-cases.mts';

const policy = (version: string) =>
  [
    `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
    `import { reactPlugins } from ${presetModule('eslint-config/react/react-plugins.mjs')};`,
    `import { thirdPartyReactRuleIds } from ${presetModule('eslint-config/react/rules/third-party-rules.mjs')};`,
    'const rules = Object.fromEntries([',
    "  ...thirdPartyReactRuleIds.filter((ruleId) => ruleId !== 'react-x/no-leaked-conditional-rendering'),",
    "  'react-hooks/exhaustive-deps',",
    "  'jsx-a11y/click-events-have-key-events',",
    "  'jsx-a11y/alt-text',",
    "].map((ruleId) => [ruleId, 'error']));",
    'export default [{',
    "  files: ['src/**/*.tsx'],",
    '  languageOptions: { parser: tseslint.parser, parserOptions: { ecmaFeatures: { jsx: true } } },',
    "  plugins: { 'react-x': reactPlugins['react-x'], 'react-dom': reactPlugins['react-dom'],",
    "    'react-web-api': reactPlugins['react-web-api'], 'react-hooks': reactPlugins['react-hooks'],",
    "    'jsx-a11y': reactPlugins['jsx-a11y'] },",
    `  settings: { 'react-x': { version: ${JSON.stringify(version)} } },`,
    '  rules,',
    '}];',
  ].join('\n');

const component = [
  "import { createContext, forwardRef, useEffect, useState } from 'react';",
  'const Theme = createContext({});',
  'export function List({ items }: { items: string[] }) {',
  '  const [count, setCount] = useState(0);',
  '  useEffect(() => { const id = setInterval(() => setCount(count + 1), 1000); }, []);',
  '  return (',
  '    <Theme.Provider value={{ count }}>',
  '      <div onClick={() => setCount(1)}>{items.map((item, i) => <span key={i}>{item}</span>)}</div>',
  '      <img src="a.png" /><button>b</button><a href="x" target="_blank">x</a>',
  '    </Theme.Provider>',
  '  );',
  '}',
  'export const Field = forwardRef<HTMLInputElement>((props, ref) => <input ref={ref} {...props} />);',
].join('\n');

function projectOn(version: string): string {
  const root = createProject('nitpicker-wrapped-rules-', {
    'policy.mjs': policy(version),
    'package.json': JSON.stringify({ name: 'app' }),
    'src/list.tsx': component,
  });
  removedAfterAll(root);
  return root;
}

const older = projectOn('18.2.0');
const newer = projectOn('19.1.0');

const hooksPolicy = [
  `import tseslint from ${JSON.stringify(import.meta.resolve('typescript-eslint'))};`,
  `import { reactPlugins } from ${presetModule('eslint-config/react/react-plugins.mjs')};`,
  'export default [{',
  "  files: ['**/*.{ts,tsx}'],",
  '  languageOptions: { parser: tseslint.parser, parserOptions: { ecmaFeatures: { jsx: true } } },',
  "  plugins: { 'react-hooks': reactPlugins['react-hooks'] },",
  "  rules: { 'react-hooks/rules-of-hooks': 'error' },",
  '}];',
].join('\n');

const hookCases = [...exemptHookCases, ...keptHookCases];
const hooks = createProject('nitpicker-hook-exemptions-', {
  'policy.mjs': hooksPolicy,
  'package.json': JSON.stringify({ name: 'app' }),
  ...Object.fromEntries(
    hookCases.map(([, file, code], index) => [`case-${String(index)}/${file}`, code]),
  ),
});
removedAfterAll(hooks);

const HOOK_PATTERNS = ['case-*/**/*.{ts,tsx}'];

async function reported(
  root: string,
  engine: string,
  patterns: readonly string[] = ['src/**/*.tsx'],
): Promise<string[]> {
  const lines = await reportedLines(
    { root, patterns, engine, environment: process.env },
    (file, { ruleId, line, column, message }) => [file, line, column, ruleId, message].join(' | '),
  );
  return lines.sort();
}

async function staged(
  root: string,
  patterns: readonly string[] = ['src/**/*.tsx'],
): Promise<unknown[]> {
  const plugins: unknown[] = [];
  await lintProject({
    root,
    patterns,
    spawnReport: (argumentList, run) => {
      const config = argumentList[argumentList.indexOf('--config') + 1];
      const text: unknown = JSON.parse(readFileSync(String(config), 'utf8'));
      plugins.push(...[fieldOf(text, 'jsPlugins') ?? []].flat());
      return spawnJsonAsync(argumentList, run);
    },
  });
  return plugins;
}

function notedLines(lines: readonly string[]): number {
  return lines.filter((line) => line.includes(upgradeNote('react', 19))).length;
}

describe('wrapped third-party rules the engine runs', () => {
  it.skipIf(findEngine(process.env) === undefined)(
    'are replayed in Node with the hints and notes of their modules, as the plugin host reports them',
    async () => {
      const engine = String(findEngine(process.env));
      const [olderEngine, olderRules, newerEngine, newerRules] = await Promise.all([
        reported(older, engine),
        reported(older, 'off'),
        reported(newer, engine),
        reported(newer, 'off'),
      ]);

      expect([olderEngine, newerEngine]).toEqual([olderRules, newerRules]);
      expect(Math.min(olderEngine.length, newerEngine.length)).toBeGreaterThan(6);
      expect([notedLines(olderEngine), notedLines(newerEngine)]).toEqual([1, 0]);
    },
  );

  it.skipIf(findEngine(process.env) === undefined)('stage no JavaScript plugin', async () => {
    expect(await staged(older)).toEqual([]);
    expect(await staged(newer)).toEqual([]);
  });

  it.skipIf(findEngine(process.env) === undefined)(
    'keep the preset exemptions of rules-of-hooks without the plugin host',
    async () => {
      const engine = String(findEngine(process.env));
      const [fromEngine, fromRules] = await Promise.all([
        reported(hooks, engine, HOOK_PATTERNS),
        reported(hooks, 'off', HOOK_PATTERNS),
      ]);

      expect(fromEngine).toEqual(fromRules);
      expect(fromEngine.length).toBeGreaterThanOrEqual(keptHookCases.length);
      expect(await staged(hooks, HOOK_PATTERNS)).toEqual([]);
    },
  );
});
