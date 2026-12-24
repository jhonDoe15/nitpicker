import { describe, expect, it } from 'vitest';
import type { EslintFinding } from '../typed/engine.mts';
import { type RatchetPlan, withRatchets } from './ratchets.mts';

const FINDING: EslintFinding = {
  tool: 'eslint-lint',
  rule: 'complexity',
  path: 'src/a.ts',
  identity: 'x',
  message: 'x',
  classification: 'enforceable',
};

describe('the ratchets of ESLint findings', () => {
  it('adds up the uses of one group and anchors no finding without a text hash', () => {
    const plan: RatchetPlan = { kind: 'count', key: 'k', uses: 2 };

    const ratcheted = withRatchets([FINDING, FINDING], [plan, plan]);

    expect(ratcheted.map(({ anchor, ratchet }) => [anchor, ratchet?.value])).toEqual([
      [undefined, 4],
      [undefined, 4],
    ]);
  });

  it('names a function without a symbol in the message about a metric that grew', () => {
    const [ratcheted] = withRatchets([FINDING], [{ kind: 'metric', label: 'size', value: 9 }]);

    expect(ratcheted?.ratchet).toEqual({
      key: 'metric:occurrence:1',
      value: 9,
      worseAllowedForm: 'Put new code in a new function.',
      worseMessage:
        'This function size grew from {base} to 9. Put new code in a new function. If this is ' +
        'intended, add {"rule":"complexity","paths":["src/a.ts"],"reason":"..."} to "exceptions" ' +
        'in nitpicker.config.json.',
    });
  });
});
