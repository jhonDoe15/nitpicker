import { describe, expect, it } from 'vitest';
import type { TargetData } from '../engine/registry-data.mts';
import type { FileInfo, Reference } from '../typed/context-types.mts';
import { platformModules, unreadMembers } from './unread-props.mts';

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

function names(target: TargetData, references: readonly Reference[], modules = new Set<string>()) {
  return unreadMembers(target, { references, modules }).map(({ name }) => name);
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
    const file: FileInfo = {
      path: 'ui/Button.tsx',
      package: undefined,
      packageDir: undefined,
      role: 'production',
      insideProject: true,
    };
    const modules = platformModules(
      new Map([
        ['/ui/Button.tsx', file],
        ['/ui/Button.ios.tsx', file],
        ['/ui/Link.tsx', file],
      ]),
    );

    expect([...modules]).toEqual(['/ui/Button']);
    expect(names(BUTTON, [CALL], new Set(modules))).toEqual([]);
  });
});
