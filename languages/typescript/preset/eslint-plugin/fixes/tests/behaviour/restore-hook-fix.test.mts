import { describe, expect, it } from 'vitest';
import { restoreHookFix } from '../restore-hook-fix.mts';
import { callOf, fixedBy } from '../../support/test-support/probe.mts';

const HOOK = '\n\nafterEach(() => {\n  vi.useRealTimers();\n});';

function restored(code: string): string | undefined {
  return fixedBy(code, 'CallExpression[callee.property.name="useFakeTimers"]', (node, context) =>
    restoreHookFix(context.sourceCode, callOf(node), 'useFakeTimers'),
  );
}

describe('restoreHookFix', () => {
  it('adds the hook inside a describe variant such as describe.skip', () => {
    expect(restored("describe.skip('s', () => {\nvi.useFakeTimers();\n});")).toStrictEqual(
      "describe.skip('s', () => {\nvi.useFakeTimers();\n\nafterEach(() => {\n  vi.useRealTimers();\n});\n});",
    );
  });

  it('anchors the hook after the whole statement when the block is not a describe body', () => {
    const code = "suites[0]('s', () => {\nvi.useFakeTimers();\n});";
    expect(restored(code)).toStrictEqual(`${code}${HOOK}`);
  });

  it('anchors after a block owned by a call that has no name', () => {
    const code = "load()('s', () => {\nvi.useFakeTimers();\n});";
    expect(restored(code)).toStrictEqual(`${code}${HOOK}`);
  });

  it('offers nothing when the call has no subject to restore', () => {
    expect(
      fixedBy('useFakeTimers();', 'CallExpression', (node, context) =>
        restoreHookFix(context.sourceCode, callOf(node), 'useFakeTimers'),
      ),
    ).toBeUndefined();
  });
});
