import { withJavascriptOracle } from '../engine/notices/javascript-oracle.mts';
import { withEngineNotices } from '../engine/notices/notice-scope.mts';
import { describe, expect, it } from 'vitest';
import { findNearDuplicates } from './engine.mts';
import type { ProveLogic, SkippedPair } from './engine.mts';
import { proveSameLogic } from './proof/prove.mts';
import { COPIES } from './test-support/copies.mts';
import { javascriptUnits } from './test-support/javascript.mts';

const UNREADABLE = 'copies.js#alignTop';
const SWITCH = 'NITPICKER_NEAR_DUPLICATE_ENGINE';

function failingOn(id: string): ProveLogic {
  return (sides) => {
    if (sides.some(({ unit }) => 'id' in unit && unit.id === id)) {
      throw new TypeError('cannot read this unit');
    }
    return proveSameLogic(sides);
  };
}

describe('a pair of functions that cannot be compared', () => {
  it('costs that pair and keeps every other finding', () => {
    const failed: SkippedPair[] = [];
    const units = javascriptUnits(COPIES, { file: 'copies.js' });
    const findings = findNearDuplicates(units, {
      onSkipped: (skipped) => failed.push(skipped),
      proveLogic: failingOn(UNREADABLE),
    });

    expect(findings.map(({ units: pair }) => pair)).toEqual([
      ['copies.js#addWeights', 'copies.js#sumWeights'],
      ['copies.js#jwkMiddleware', 'copies.js#jwtMiddleware'],
      ['copies.js#readUri', 'copies.js#readUrl'],
    ]);
    expect(failed).toEqual([
      { units: ['copies.js#alignBottom', UNREADABLE], reason: 'cannot read this unit' },
    ]);
  });
});

describe('the engine search without a usable engine run', () => {
  const environment = { NITPICKER_ENGINE: process.execPath };

  it('keeps the JavaScript search when two functions share one identity', () => {
    const units = javascriptUnits(COPIES, { file: 'copies.js' });
    const repeated = [...units, ...units.slice(0, 1)];

    expect(findNearDuplicates(repeated, { environment })).toEqual(
      withJavascriptOracle(() => findNearDuplicates(repeated)),
    );
  });

  it('turns an input that cannot be written into a failure notice', async () => {
    const units = javascriptUnits(COPIES, { file: 'copies.js' }).map((unit) => ({
      ...unit,
      tree: Object.assign({}, unit.tree, {
        toJSON(): never {
          throw new TypeError('no json');
        },
      }),
    }));
    const { value, failures } = await withEngineNotices(() =>
      Promise.resolve(findNearDuplicates(units, { environment, withoutEngine: 'notice' })),
    );

    expect([value, failures.map(({ message }) => message.split('. ')[0])]).toEqual([
      [],
      [
        'The near-duplicate check did not run: the engine failed: its input could not be written: TypeError: no json',
      ],
    ]);
  });
});

describe('a required engine search that fails', () => {
  it('fails after checking that every function could be compared', () => {
    const units = javascriptUnits(COPIES, { file: 'copies.js' });
    const required = { NITPICKER_ENGINE: process.execPath, [SWITCH]: 'required' };

    expect(() => findNearDuplicates(units, { environment: required })).toThrow(
      /near-duplicate-search ended with status/u,
    );
  });
});
