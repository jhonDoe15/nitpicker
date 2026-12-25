import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import * as typescriptParser from '@typescript-eslint/parser';
import { Linter, RuleTester } from 'eslint';
import { afterAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { placed, withWritten } from './answers/case-files.mts';
import { engineCases } from './answers/engine-case.mts';
import { engineRule } from './engine-rule.mts';
import { namedMessage } from './message-ids.mts';
import { testsWithoutOffers } from './offers.mts';
import { runOnEngine } from './run-on-engine.mts';

const config = { languageOptions: { parser: typescriptParser } };
const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-cases-test-'));
const scratch = path.join(root, 'scratch');
const [tested] = engineCases({}, { valid: [{ code: 'new', filename: 'a.ts' }], invalid: [] });

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function placedAt(filename: string, code: string) {
  if (tested === undefined) {
    throw new Error('no case');
  }
  return placed({ ...tested, filename, code }, 0, scratch);
}

describe('the files of a case', () => {
  it('puts back a file that was there', () => {
    const file = path.join(root, 'kept.ts');
    writeFileSync(file, 'old');
    const seen = withWritten([placedAt(file, 'new')], () => readFileSync(file, 'utf8'));
    expect([seen, readFileSync(file, 'utf8')]).toEqual(['new', 'old']);
  });

  it('removes a file and its folders when they were not there', () => {
    const file = path.join(root, 'made/for/it.ts');
    expect(withWritten([placedAt(file, 'new')], () => existsSync(file))).toBe(true);
    expect(existsSync(path.join(root, 'made'))).toBe(false);
  });

  it('leaves nothing behind when a file cannot be written', () => {
    const file = path.join(root, 'plain');
    writeFileSync(file, 'text');
    const cases = [placedAt(path.join(root, 'first/one.ts'), 'new'), placedAt(`${file}/a.ts`, 'b')];
    expect(() => withWritten(cases, () => 1)).toThrow();
    expect(existsSync(path.join(root, 'first'))).toBe(false);
  });

  it('never writes into the repository, and copies what is beside the file', () => {
    const file = path.join(import.meta.dirname, 'not-there.ts');
    const place = placedAt(file, 'new');
    expect(place.file).toBe(path.join(scratch, '0', file));
    const names = withWritten([place], () => readdirSync(path.dirname(place.file)));
    expect(names.toSorted()).toEqual([...readdirSync(import.meta.dirname), 'not-there.ts'].sort());
    expect(existsSync(file)).toBe(false);
  });
});

describe('the message of a finding', () => {
  it('finds the id and the data, the template with the most words first', () => {
    const messages = { any: '{{what}}.', named: 'No {{what}} in {{where}}.' };
    expect(namedMessage(messages, 'No loop in a.ts.')).toEqual({
      messageId: 'named',
      data: { what: 'loop', where: 'a.ts' },
    });
    expect(namedMessage(messages, 'Other.')).toEqual({ messageId: 'any', data: { what: 'Other' } });
    expect(namedMessage(messages, 'No match')).toBeUndefined();
  });

  it('wants the same value for a name that is used twice', () => {
    const messages = { twice: '{{a}} and {{a}}' };
    expect(namedMessage(messages, 'x and x')?.data).toEqual({ a: 'x' });
    expect(namedMessage(messages, 'x and y')).toBeUndefined();
  });
});

describe('a run without offers', () => {
  it('drops the outputs and the suggestions, and keeps the errors', () => {
    const errors = [{ messageId: 'a', suggestions: [{ messageId: 'b', output: 'y' }] }, 'text'];
    const tests = { valid: [], invalid: [{ code: 'x', output: 'z', errors }] };
    expect(testsWithoutOffers(tests).invalid).toEqual([
      { code: 'x', errors: [{ messageId: 'a' }, 'text'] },
    ]);
    const counted = { valid: [], invalid: [{ code: 'x', errors: 2 }] };
    expect(testsWithoutOffers(counted)).toEqual(counted);
  });
});

it('refuses a title that does not start with the name of a rule', () => {
  const run = { rule: { create: () => ({}) }, config, tests: { valid: [], invalid: [] } };
  expect(() => {
    runOnEngine({ ...run, tester: new RuleTester(), title: 'some calls', policy: {} });
  }).toThrow('Start the title "some calls" with the name of the rule it tests.');
});

it.runIf(findEngine(process.env) !== undefined)('replays the findings of each case', () => {
  const name = 'no-accumulating-spread';
  const found = 'const c = names.reduce((all, name) => [...all, name], []);';
  const tests = { valid: ['a = b;'], invalid: [{ code: found, errors: 1 }] };
  const rule = engineRule({ name, rule: { create: () => ({}) }, config, tests, policy: {} });
  const linted = (code: string) =>
    new Linter().verify(code, {
      ...config,
      plugins: { engine: { rules: { [name]: rule } } },
      rules: { [`engine/${name}`]: 'error' },
    });
  expect(linted('a = b;')).toEqual([]);
  expect(linted(found)).toMatchObject([{ line: 1, ruleId: `engine/${name}` }]);
  expect(() => linted('other;')).toThrow('The engine has no answer for this code');
  expect(linted('\uFEFFa = b;')).toEqual([]);
});
