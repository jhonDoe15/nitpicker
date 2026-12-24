import { describe, expect, it } from 'vitest';
import { causeIndex } from './stability-cause.mts';

const context = {
  modules: ['a/x'],
  group: (module: string) => module.split('/')[0] ?? '',
  unitOf: (module: string) => module.split('/')[0] ?? '',
  labelOf: (_level: string, module: string) => module,
  fileOf: (module: string) => module,
  role: () => ({ kind: 'other' }),
  facePackages: new Map<string | undefined, Set<string>>(),
};

describe('the cause of an edge to a module that is not listed', () => {
  it('shows the unlisted unit with no files', () => {
    const cause = causeIndex(context, [{ source: 'b/y', target: 'c/z' }]);

    expect(cause({ level: 'unit', source: 'b', target: 'c' })).toEqual({
      folders: [],
      units: [{ unit: '', folders: [], files: [], count: 0 }],
    });
  });
});
