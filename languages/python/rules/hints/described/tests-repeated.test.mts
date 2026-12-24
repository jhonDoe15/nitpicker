import { describe, expect, it } from 'vitest';
import { describeRuleFinding } from '../../typed/rule-hint-views.mts';
import { allowedForm } from './test-support/allowed-form.mts';

const lookedUpTwice = (call: string) =>
  `\`${call}\` runs twice: once to test the result and once more to use it, with nothing in between that could change the answer`;
const recursion = (call: string, name: string) =>
  `\`${call}\` is called twice with the same arguments in one run of \`${name}\`, so every level of the recursion doubles the work and the cost grows exponentially with depth`;
const climbs = (name: string, search: string) =>
  `This loop climbs from \`${name}\` towards the root and runs \`${search}\` at every level, so one lookup costs depth times width, and near the root that is the whole tree`;

describe('test and repeated work descriptions', () => {
  it.each([
    [
      'constant-lookup-in-loop',
      'config.get("a")',
      '`config.get("a")` performs the same constant lookup on every pass of this loop',
    ],
    [
      'constant-lookup-in-loop',
      'url|urlparse(BASE)',
      '`urlparse(BASE)` parses the same constant URL on every pass of this loop',
    ],
    ['subtree-search-per-ancestor', 'find(node)', climbs('node', 'find(node)')],
    ['subtree-search-per-ancestor', 'item|item.find', climbs('item', 'item.find')],
    ['repeated-call', 'get(key)', lookedUpTwice('get(key)')],
    ['repeated-call', 'call|get(a|b)', lookedUpTwice('get(a|b)')],
    ['repeated-call', 'recursion|walk|walk(node)', recursion('walk(node)', 'walk')],
    ['repeated-call', 'recursion|walk', recursion('walk(arg)', 'walk')],
    ['repeated-call', 'recursion', recursion('fn(arg)', 'fn')],
    [
      'copy-pasted-tests',
      'test_total',
      'Test `test_total` repeats the body of <count> others and differs only in its literals',
    ],
    [
      'copy-pasted-tests',
      'test_total:3',
      'Test `test_total` repeats the body of 3 others and differs only in its literals',
    ],
    [
      'mock-without-spec',
      'patch of shop.send',
      'The patch of shop.send has no `autospec`, so the replacement accepts any call and keeps passing when the signature changes',
    ],
    [
      'mock-without-spec',
      'Mock()',
      '`Mock()` has no spec, so it answers any attribute and any call and keeps passing when the class changes',
    ],
    [
      'patch-misses-lookup',
      'shop.mailer.send',
      '`shop.mailer.send` is patched where it is defined, not where the code looks it up',
    ],
    [
      'patch-misses-lookup',
      'shop.mailer.send (looked up as shop.checkout.send)',
      'The patch replaces `shop.mailer.send` where it is defined, but the code under test looks it up as `shop.checkout.send`, which still holds the original',
    ],
    ['conditional-assertion-in-test', 'test_a: unknown', 'Test `test_a` asserts inside a branch'],
    [
      'simpler-boolean-logic',
      'swap a',
      'Write this boolean logic in its simpler exact form: `a`, with the two branches swapped',
    ],
    [
      'simpler-boolean-logic',
      'a or b',
      'Write this boolean logic in its simpler exact form: `a or b`',
    ],
  ])('describe %s for %s', (rule, subject, description) => {
    expect(describeRuleFinding(rule, subject)).toBe(description);
  });

  it.each([
    [
      'repeated-call',
      'recursion|walk',
      'Call it once and keep the result in a local, or remember the answers per argument with `@functools.cache` or a `dict`.',
    ],
    [
      'repeated-call',
      'get(key)',
      'Keep the first result in a local and use that (`found = lookup(key); if found is not None: ...`).',
    ],
  ])('name the allowed form of %s for %s', (rule, subject, form) => {
    expect(allowedForm(rule, subject)).toBe(form);
  });
});
