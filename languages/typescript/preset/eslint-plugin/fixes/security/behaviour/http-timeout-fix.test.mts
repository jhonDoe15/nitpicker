import { describe, expect, it } from 'vitest';
import { httpTimeoutFix } from '../../security/http-timeout-fix.mts';
import { callOf, fixedBy } from '../../support/test-support/probe.mts';

function timed(code: string, client: string, call: string): string | undefined {
  return fixedBy(code, 'Program > ExpressionStatement > CallExpression', (node, context) =>
    httpTimeoutFix(context.sourceCode, callOf(node), {
      found: { client, call },
      axiosPosition: (method) => (method === 'get' ? 1 : undefined),
    }),
  );
}

describe('httpTimeoutFix', () => {
  it('adds a signal to fetch', () => {
    expect(timed('fetch(url);', 'fetch', 'fetch()')).toStrictEqual(
      'fetch(url, { signal: AbortSignal.timeout(10000) });',
    );
  });

  it('adds a timeout to an axios method', () => {
    expect(timed('axios.get(url);', 'axios', 'axios.get()')).toStrictEqual(
      'axios.get(url, { timeout: 10000 });',
    );
  });

  it.each([
    ['fetch(...args);', 'fetch', 'fetch()'],
    ['(0, pick())(url);', 'got', 'got()'],
    ['(first || second)(url);', 'fetch', 'fetch()'],
    ['axios(url);', 'axios', 'axios()'],
    ['axios.create();', 'axios', 'axios.create()'],
    ['axios.all(url);', 'axios', 'axios.all()'],
  ])('leaves %s alone', (code, client, call) => {
    expect(timed(code, client, call)).toBeUndefined();
  });
});
