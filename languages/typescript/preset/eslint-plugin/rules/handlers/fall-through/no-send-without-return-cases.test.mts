import { readFileSync } from 'node:fs';
import path from 'node:path';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-send-without-return.mts';

const ROOT = path.resolve(import.meta.dirname, '../../../../../../..');
const SHARED = path.join(ROOT, 'engine/tests/send_without_return');
const CASE_FILES = [
  'refusals',
  'places',
  'after',
  'callbacks',
  'promises',
  'everyday',
  'realistic',
  'flags',
  'more_places',
  'conditions',
  'statements',
  'real_places',
  'review_places',
  'review_misses',
  'review_small',
];
const MARK = ' //~ ';

const messages = new Map(
  readFileSync(path.join(SHARED, 'messages.tsv'), 'utf8')
    .trimEnd()
    .split('\n')
    .map((line): [string, string] => {
      const [kind = '', message = ''] = line.split('\t');
      return [kind, message];
    }),
);

function expectedOf(mark: string, line: number) {
  const [kind = '', ...text] = mark.split(' ');
  const message = messages.get(kind);
  if (message === undefined) {
    throw new Error(`No message for ${kind}.`);
  }
  return { message: message.replace('{text}', () => text.join(' ')), line };
}

function caseOf(block: string) {
  const [name = '', ...lines] = block.trimEnd().split('\n');
  const errors = lines.flatMap((line, index) => {
    const mark = line.split(MARK)[1];
    return mark === undefined ? [] : [expectedOf(mark, index + 1)];
  });
  return { name, code: lines.map((line) => line.split(MARK)[0]).join('\n'), errors };
}

const tester = typescriptRuleTester();

for (const file of CASE_FILES) {
  const text = readFileSync(path.join(SHARED, 'cases', `${file}.txt`), 'utf8');
  const cases = text.split(/^=== /mu).slice(1).map(caseOf);
  tester.run(`no-send-without-return: ${file}`, rule, {
    valid: cases
      .filter(({ errors }) => errors.length === 0)
      .map(({ name, code }) => ({ name, code })),
    invalid: cases.filter(({ errors }) => errors.length > 0),
  });
}
