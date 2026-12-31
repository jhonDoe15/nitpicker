import { describe, expect, it } from 'vitest';
import { useTemporaryProjects } from '../../test-support/temporary-projects.mts';
import { findingsOfRules } from '../test-support/rule-findings.mts';

const { projectWith } = useTemporaryProjects('nitpicker-function-limits-');
const FUNCTION_LIMITS = [
  'function-lines-limit',
  'function-statements-limit',
  'function-parameters-limit',
];
const PURE = /\. Code you move to domain\/ must be pure: /u;

function functionOf(statements: number, lines = statements): string {
  const body = Array.from({ length: lines }, (_, index) =>
    index < statements ? `  run(${String(index)});\n` : '  // later\n',
  );
  return `export function big() {\n${body.join('')}}\n`;
}

function limitsOf(files: Record<string, string>, sourceRoots = ['src']) {
  return findingsOfRules(FUNCTION_LIMITS, {
    projectRoot: projectWith(files),
    policy: { layout: { sourceRoots } },
  });
}

describe('what a function over a limit is told', () => {
  it('says that nested functions count, and where to move them', () => {
    expect(limitsOf({ 'src/a.ts': functionOf(1, 58) }).map(({ message }) => message)).toEqual([
      'big has 60 lines; limit is 50. Nested functions count: move inner functions to module level, passing what they close over as one object. If this is intended, add {"rule":"function-lines-limit","paths":["src/a.ts"],"function":"big","reason":"..."} to "exceptions" in nitpicker.config.json.',
    ]);
  });

  it('says how to split one with too many statements', () => {
    expect(limitsOf({ 'src/a.ts': functionOf(16) }).map(({ message }) => message)).toEqual([
      'big has 16 statements; limit is 15. Split by responsibility and name each part for what it checks or does. If this is intended, add {"rule":"function-statements-limit","paths":["src/a.ts"],"function":"big","reason":"..."} to "exceptions" in nitpicker.config.json.',
    ]);
  });

  it.each([
    ['src/main/features/cart/adapters/checkout.ts', true],
    ['web/main/features/cart/index.ts', true],
    ['src/main/features/cart/domain/checkout.ts', false],
    ['src/main/features/checkout.ts', false],
    ['src/main/shared/checkout.ts', false],
    ['src/legacy/main/features/cart/checkout.ts', false],
  ])('names what domain/ asks for where code can move there: %s, %s', (file, isNamed) => {
    const found = limitsOf({ [file]: functionOf(16, 58) }, ['src', 'web']);

    expect(found.map(({ message }) => PURE.test(message))).toEqual([isNamed, isNamed]);
  });

  it('keeps the identity of a function when one of the same name is added above it', () => {
    const handler = (name: string) =>
      `{\n  function handler(${name}, b, c, d) {\n    return ${name};\n  }\n}\n`;
    const identities = (text: string) =>
      limitsOf({ 'src/a.ts': text }).map(({ identity }) => identity);
    const last = 'function:handler:occurrence:1:source:17e4968f43bf20b7bd295d1f';

    expect(identities(handler('z'))).toEqual([last]);
    expect(identities(handler('y') + handler('z'))).toEqual([
      'function:handler:occurrence:1:source:a9055e6180f638b52125b610',
      last,
    ]);
  });
});
