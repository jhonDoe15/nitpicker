import { describe, expect, it } from 'vitest';
import { probed } from '../../../test-support/probes/probe.mts';
import { calleeName, literalText } from './call-text.mts';

describe('call text', () => {
  it('names a callee only when it is written as a plain name', () => {
    const code = 'run(); api.load(); api["load"](); api.items[0](); factory()();';

    expect(
      probed(code, 'Program > ExpressionStatement > CallExpression > .callee', calleeName),
    ).toEqual(['run', 'load', undefined, undefined, undefined]);
  });

  it('reads fixed text from a literal or a template without parts', () => {
    expect(
      probed('use("a", `b`, `c${d}`, 1, e);', 'CallExpression > .arguments', literalText),
    ).toEqual(['a', 'b', undefined, undefined, undefined]);
  });

  it('reads no text from a tagged template with an invalid escape', () => {
    expect(probed('tag`\\u`;', 'TaggedTemplateExpression > .quasi', literalText)).toEqual([
      undefined,
    ]);
  });
});
