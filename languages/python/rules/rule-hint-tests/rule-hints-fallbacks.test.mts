import { describe, expect, it } from 'vitest';
import { describeRuleFinding, withHint } from '../typed/rule-hint-views.mts';
import { route, sample } from '../test-support/hint-samples.mts';

describe('hints at their edges', () => {
  it('refuse to describe a rule that has no description', () => {
    expect(() => describeRuleFinding('no-such-rule', 'x')).toThrow(
      new TypeError('No description for rule no-such-rule'),
    );
  });

  it('take numbers from the data of a finding into the allowed form', () => {
    const finding = sample({ tool: 'python-rules', rule: 'regex-part-defect' });

    expect(withHint({ ...finding, hintData: { hint: 7, dropped: true } })['allowedForm']).toBe('7');
  });

  it('name the standard logger when the libraries name none', () => {
    expect(withHint(sample({ tool: 'ruff', rule: 'T201' }), {}).message).toBe(
      `The base message. Use \`logging\`: \`logger = logging.getLogger(__name__)\`, then \`logger.info(...)\`. For program output, take a \`TextIO\` parameter and write with \`out.write(...)\` or \`print(..., file=out)\`; the entry point passes \`sys.stdout\`. ${route('T201')}`,
    );
  });
});
