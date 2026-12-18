import { describe, expect, it } from 'vitest';
import { keptNeedles } from '../test-support/reports.mts';

const RULE = 'no-restricted-properties';
const TEXT =
  "'Math.random' is restricted from being used. Math.random() is predictable, so it must not make ids or tokens.";

function reportsOf(count: number) {
  return Array.from({ length: count }, (_, occurrence) => ({
    needle: 'Math.random',
    occurrence,
    text: TEXT,
  }));
}

describe('Math.random outside ids and tokens', () => {
  it('drops jitter, sampling, picks and display values', () => {
    const source = `const delay = base * 2 ** attempt + Math.random() * 200;
if (Math.random() < 0.05) report();
const pick = items[Math.floor(Math.random() * items.length)];
const style = { width: \`\${Math.random() * 100}%\` };
const shown = Math.random().toFixed(2);
items.sort(() => Math.random() - 0.5);
const wait = Math.random() > 0.5 ? 100 : 200;
jitter = Math.random();
getFormatter()(Math.random());
format(Math.random());
const roll = Math.random;
items.map(Math.random);
Math.random() ? first() : second();
`;
    expect(keptNeedles('src/retry.ts', source, RULE, reportsOf(13))).toStrictEqual([]);
  });

  it('keeps values that become ids, tokens or keys', () => {
    const source = `const id = Math.random().toString(36).slice(2);
const requestId = \`req-\${Math.random()}\`;
session.token = Math.floor(Math.random() * 1e9);
function makeKey() { return Math.random(); }
const nonce = () => Math.random() * 1e6;
const userId = Math.floor(Math.random() * 1e9) | 0;
const token = String(Math.random());
const salt = ready ? Math.random() : 0;
counter.sessionId += Math.random();
const keys = [Math.random()];
const tokens = Array.from({ length: 3 }, () => Math.random());
class Account { get uid() { return Math.random(); } }
signToken(Math.random());
ready && Math.random();
items[0] = Math.random();
const config = { 'sessionId': Math.random() };
class Holder { #nonce = Math.random(); }
const named = { [name]: Math.random() };
return Math.random();
export default () => Math.random();
new Thing(Math.random());
`;
    expect(keptNeedles('src/ids.ts', source, RULE, reportsOf(21))).toHaveLength(21);
  });

  it('keeps the domain ban, which has its own message', () => {
    const source = 'const delay = Math.random() * 200;\n';
    const reports = [
      { needle: 'Math.random', text: 'domain/ code does not read the clock or randomness' },
    ];
    expect(keptNeedles('src/domain/delay.ts', source, RULE, reports)).toHaveLength(1);
  });
});
