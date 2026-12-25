import { describe, expect, it } from 'vitest';
import type { TargetData } from '../engine/registry-data.mts';
import type { FileInfo, Reference } from '../typed/context-types.mts';
import { platformVariants, unreadMembers, type Variants } from './unread-props.mts';

const CALL: Reference = {
  kind: 'call',
  passes: { names: new Set(['tone']), all: false },
  role: 'production',
  packageDir: undefined,
};
const BUTTON: TargetData = {
  name: 'Button',
  kind: 'component',
  package: undefined,
  members: [{ name: 'tone', fileName: '/ui/Button.tsx', line: 1, unread: true }],
  refs: [CALL],
};

const NO_VARIANTS: Variants = { modules: new Set(), exported: new Set() };
const FILE: FileInfo = {
  path: 'ui/Button.tsx',
  package: undefined,
  packageDir: undefined,
  role: 'production',
  insideProject: true,
};

function variantsOf(files: Readonly<Record<string, string>>): Variants {
  const known = new Map(Object.keys(files).map((name) => [name, FILE]));
  return platformVariants(known, (name) => files[name] ?? '');
}

function names(target: TargetData, references: readonly Reference[], variants = NO_VARIANTS) {
  return unreadMembers(target, { references, variants }).map(({ name }) => name);
}

describe('props that callers pass and the component never reads', () => {
  it('are found when one caller names them', () => {
    expect(names(BUTTON, [CALL, { ...CALL, passes: undefined }])).toEqual(['tone']);
  });

  it('are left alone when no caller names them', () => {
    expect(names(BUTTON, [{ ...CALL, passes: undefined }])).toEqual([]);
  });

  it('are left alone when the component is used as a value', () => {
    expect(names(BUTTON, [CALL, { ...CALL, kind: 'escape' }])).toEqual([]);
  });

  it('are left alone when another platform has its own variant of the module', () => {
    const variants = variantsOf({
      '/ui/Button.tsx': '',
      '/ui/Button.ios.tsx': 'export {};',
      '/ui/Link.tsx': 'export { Button };',
    });

    expect([...variants.modules]).toEqual(['/ui/Button']);
    expect([...variants.exported]).toEqual([]);
    expect(names(BUTTON, [CALL], variants)).toEqual([]);
  });

  it('are left alone when a module with a variant for another platform exports the component', () => {
    const variants = variantsOf({
      '/ui/Layout.tsx': "export { Button as Layout } from './Button';",
      '/ui/Layout.web.tsx': 'export function Layout() {}',
    });

    expect(names(BUTTON, [CALL], variants)).toEqual([]);
    expect(names({ ...BUTTON, name: 'Link' }, [CALL], variants)).toEqual(['tone']);
  });
});
