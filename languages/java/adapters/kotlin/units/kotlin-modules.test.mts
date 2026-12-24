import { describe, expect, it } from 'vitest';
import {
  kotlinModules,
  readKotlinStructureFindings,
} from '../test-support/kotlin-metrics-views.mts';
import { useTempProjects } from '../rules/test-support/temp-projects.mts';

const FILE = 'src/main/kotlin/demo/Tiers.kt';

const { projectWith } = useTempProjects('nitpicker-kotlin-modules-');

const COUNTER = 'demo.Counter';

describe('kotlinModules', () => {
  it('maps every class of a file, facade included, to one module named after the first class', () => {
    const files = [{ file: FILE, classes: ['demo.TiersKt', COUNTER] }];
    const { moduleOf, fileOf } = kotlinModules({ functions: [], files });

    expect([...moduleOf]).toEqual([
      ['demo.TiersKt', COUNTER],
      [COUNTER, COUNTER],
    ]);
    expect([...fileOf]).toEqual([[COUNTER, FILE]]);
  });

  it('names the module after the first class by name when it is listed first', () => {
    const files = [{ file: FILE, classes: ['demo.A', 'demo.B'] }];

    expect([...kotlinModules({ functions: [], files }).fileOf]).toEqual([['demo.A', FILE]]);
  });

  it('has no module for a file without classes', () => {
    expect(kotlinModules({ functions: [], files: [{ file: FILE, classes: [] }] })).toEqual({
      moduleOf: new Map(),
      fileOf: new Map(),
    });
  });
});

describe('the nesting advice of a property initializer', () => {
  const nested = (initializer: boolean) =>
    readKotlinStructureFindings(
      {
        functions: [
          {
            file: FILE,
            name: 'table',
            start: 1,
            end: 9,
            lines: 9,
            statements: 5,
            maxControlNesting: 6,
            parameters: 0,
            complexity: 6,
            lambda: false,
            initializer,
            inline: false,
          },
        ],
        files: [],
      },
      projectWith({ [FILE]: 'val table = 1\n'.repeat(9) }),
    ).map(({ message, allowedForm, ratchet }) => [
      message.includes('Return early'),
      message.includes('Move the nested part into its own function.'),
      allowedForm,
      ratchet?.worseAllowedForm,
    ]);

  it('asks to move the nested part out, since an initializer cannot return early', () => {
    const [[returns, moves, ...forms] = []] = nested(true);
    const [[functionReturns, functionMoves] = []] = nested(false);

    expect([returns, moves, functionReturns, functionMoves]).toEqual([false, true, true, false]);
    expect(forms).toEqual([
      'Move the nested part into its own function.',
      'Put the new nested code in a new function.',
    ]);
  });
});
