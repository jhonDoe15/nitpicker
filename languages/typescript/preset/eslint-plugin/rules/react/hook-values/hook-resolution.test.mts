import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll } from 'vitest';
import { createReactRuleTester } from '../test-support/tester.mts';
import { rule } from './react-no-unstable-hook-dependency.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-hook-values-'));
const hooks = path.join(root, 'src/hooks');
const ui = path.join(root, 'src/ui');
mkdirSync(hooks, { recursive: true });
mkdirSync(ui, { recursive: true });
writeFileSync(path.join(root, 'package.json'), JSON.stringify({ dependencies: { react: '19' } }));
writeFileSync(
  path.join(hooks, 'use-filters.ts'),
  [
    'export function useFilters() { return { open: true }; }',
    'export default function useRows() { return [1]; }',
  ].join('\n'),
);
writeFileSync(
  path.join(hooks, 'index.ts'),
  [
    "export * from './use-filters';",
    "export { useFilters as useAliased, default as useDefaultRows } from './use-filters';",
  ].join('\n'),
);

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const filename = path.join(ui, 'panel.tsx');

function panel(imported: string, hook: string) {
  return `${imported}
import { useEffect } from 'react';
export function Panel() {
  const found = ${hook}();
  useEffect(() => { fetch(found); }, [found]);
  return <div />;
}`;
}

function reported(imported: string, hook: string, kind = 'object') {
  const data = { hook, kind, name: 'found', action: 'fetch', stabiliser: 'useMemo' };
  return {
    filename,
    code: panel(imported, hook),
    errors: [{ messageId: 'unstableDependency' as const, data }],
  };
}

createReactRuleTester().run('react-no-unstable-hook-dependency across files', rule, {
  valid: [
    { filename, code: panel("import { useGone } from '../hooks';", 'useGone') },
    { filename, code: panel("import { useFilters } from '../missing';", 'useFilters') },
  ],
  invalid: [
    reported("import { useFilters } from '../hooks/use-filters';", 'useFilters'),
    reported("import { useFilters } from '../hooks';", 'useFilters'),
    reported("import { useAliased } from '../hooks';", 'useAliased'),
    reported("import useRows from '../hooks/use-filters';", 'useRows', 'array'),
    reported("import { useDefaultRows } from '../hooks';", 'useDefaultRows', 'array'),
  ],
});
