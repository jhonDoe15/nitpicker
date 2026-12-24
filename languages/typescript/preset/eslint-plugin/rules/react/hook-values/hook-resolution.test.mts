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
function hookFile(name: string, text: string): void {
  writeFileSync(path.join(hooks, `${name}.ts`), text);
}

hookFile('by-name', 'const useOwn = () => ({});\nexport default useOwn;');
hookFile('inline', 'export default () => ({});');
hookFile('whole', 'const useWhole = () => ({});\nexport = useWhole;');
hookFile(
  'listed',
  "import './inline';\nfunction useInner() { return {}; }\nlog();\nexport { useInner as useListed, useInner };",
);
hookFile('link-0', 'export function useLinked() { return {}; }');
for (const index of Array.from({ length: 9 }).keys()) {
  hookFile(`link-${String(index + 1)}`, `export * from './link-${String(index)}';`);
}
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
    { filename, code: panel("import * as useFilters from '../hooks';", 'useFilters') },
    { filename, code: panel("import { useGone } from '../hooks/listed';", 'useGone') },
    { filename, code: panel("import useWhole from '../hooks/whole';", 'useWhole') },
    { filename, code: panel("import { useLinked } from '../hooks/link-9';", 'useLinked') },
  ],
  invalid: [
    reported("import { useFilters } from '../hooks/use-filters';", 'useFilters'),
    reported("import { useFilters } from '../hooks';", 'useFilters'),
    reported("import { useAliased } from '../hooks';", 'useAliased'),
    reported("import useOwn from '../hooks/by-name';", 'useOwn'),
    reported("import useInline from '../hooks/inline';", 'useInline'),
    reported("import { useListed } from '../hooks/listed';", 'useListed'),
    reported("import { useInner } from '../hooks/listed';", 'useInner'),
    reported("import { useLinked } from '../hooks/link-2';", 'useLinked'),
    reported("import useRows from '../hooks/use-filters';", 'useRows', 'array'),
    reported("import { useDefaultRows } from '../hooks';", 'useDefaultRows', 'array'),
  ],
});
