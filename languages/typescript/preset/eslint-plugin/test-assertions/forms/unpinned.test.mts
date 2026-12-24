import { rule } from '../no-unpinned-assertion.mts';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';

const ASSERT = "const assert = require('node:assert');\n";

function reported(rows: readonly (readonly [string, string])[]) {
  return rows.map(([code, messageId]) => ({ code, errors: [{ messageId }] }));
}

typescriptRuleTester().run('no-unpinned-assertion bindings and verdicts', rule, {
  valid: [
    "const { [a + b]: check, nested: { inner } } = require('node:assert'); check(value);",
    "const [first] = require('node:assert'); first(value);",
    "const { ...rest } = require('node:assert'); rest(value);",
    "const check = require('other'); check(value);",
    'const check = require(name); check(value);',
    `${ASSERT}assert.equal(value, 1);`,
    `${ASSERT}assert.ok(value > 1);`,
    `${ASSERT}assert.throws(run, TypeError);`,
    `${ASSERT}assert.fail('no');`,
    'expect(run).to.not.exist;',
    'expect(spy).to.not.be.called;',
    'expect(run()).to.not.be.rejected;',
    'expect(run).to.equal(1);',
  ],
  invalid: reported([
    ["import { 'strict' as check } from 'node:assert'; check(value);", 'unpinned'],
    ["const { ok, 'equal': eq } = require('node:assert'); ok(value);", 'unpinned'],
    ["const check = require('node:assert'); check(value);", 'unpinned'],
    [`${ASSERT}assert.ok(!value?.done);`, 'unpinned'],
    [`${ASSERT}assert.ok(value!);`, 'unpinned'],
    [`${ASSERT}assert.exists(run());`, 'unpinned'],
    [`${ASSERT}assert.throws(run);`, 'unpinnedFailure'],
    [`${ASSERT}assert.called(spy);`, 'bareCall'],
    [`${ASSERT}assert.ok(true);`, 'literalSubject'],
    ['expect(run()).to.be.ok;', 'unpinned'],
    ['expect(run()).to.not.be.ok;', 'unpinned'],
    ['expect(run()).to.exist;', 'unpinned'],
    ['expect(run()).to.not.be.null;', 'unpinned'],
    ['expect(run()).to.be.rejected;', 'unpinnedFailure'],
    ['expect(spy).to.be.called;', 'bareCall'],
  ]),
});
