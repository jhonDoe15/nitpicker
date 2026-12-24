import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { ENUM_PREDICATE_RULE } from '../../catalog/rules/review-rule-names.mts';
import { readEnums as untypedReadEnums, withProjectEnumPredicates } from './enum-predicates.mts';
import type { JavaFinding } from '../typed/java-values.mts';

type Enums = ReadonlyMap<string, readonly { constants: string[] }[]>;

const readEnums: (projectRoot: string) => Enums = untypedReadEnums;
const { temporaryRoot } = useGitFixtures();
const MESSAGE = 'These comparisons list only some constants of an enum of the project.';
const ORDERS = 'src/main/java/shop/Orders.java';
const STATE = 'package lib;\npublic enum State { OPEN, PAID, SHIPPED }\n';

function project(files: Readonly<Record<string, string>>): string {
  const root = temporaryRoot('enum-reading-');
  writeFiles(root, files);
  return root;
}

function finding(overrides: Partial<JavaFinding> = {}): JavaFinding {
  return {
    tool: 'pmd',
    rule: ENUM_PREDICATE_RULE,
    path: ORDERS,
    identity: 'line 3',
    message: MESSAGE,
    location: { line: 3 },
    ...overrides,
  };
}

function orders(statement: string, imports: string): string {
  return `${imports}\nclass Orders {\n${statement}\n}\n`;
}

function judged(statement: string, imports: string, files: Readonly<Record<string, string>>) {
  const root = project({ [ORDERS]: orders(statement, imports), ...files });
  const statementLine = imports.split('\n').length + 2;
  return withProjectEnumPredicates([finding({ location: { line: statementLine } })], root).map(
    ({ message }) => message,
  );
}

describe('reading the enums of a project', () => {
  it('lists an enum without a body with no declaration', () => {
    const root = project({ 'src/A.java': 'enum Broken\n' });

    expect([...readEnums(root)]).toEqual([['Broken', []]]);
  });
});

const NAMED = 'These comparisons list only some constants of State.';

describe('a comparison of statically imported constants', () => {
  const both = 'boolean a = s == OPEN || s == PAID;';

  it('names the one enum of the wildcard that has more constants', () => {
    expect(judged(both, 'import static lib.State.*;', { 'src/State.java': STATE })).toEqual([
      NAMED,
    ]);
  });

  it('is dropped when two wildcard owners have the constants', () => {
    const files = {
      'src/State.java': STATE,
      'src/Phase.java': 'package lib;\npublic enum Phase { OPEN, PAID, LATE }\n',
    };
    const imports = 'import static lib.State.*;\nimport static lib.Phase.*;';

    expect(judged(both, imports, files)).toEqual([]);
  });

  it('is dropped when the wildcard owner is not an enum of the project', () => {
    const files = { 'src/State.java': STATE };

    expect(judged(both, 'import static lib.Constants.*;', files)).toEqual([]);
  });
});

describe('two enums of one name', () => {
  it('takes the imported one over another package', () => {
    const files = {
      'src/lib/State.java': STATE,
      'src/other/State.java': 'package other;\npublic enum State { OPEN, PAID }\n',
    };
    const statement = 'boolean a = s == State.OPEN || s == State.PAID;';

    expect(judged(statement, 'package shop;\nimport lib.State;', files)).toEqual([NAMED]);
  });
});

describe('a finding that cannot be read', () => {
  it('is dropped when its file is gone or it has no location', () => {
    const gone = finding({ path: 'src/Gone.java' });
    const nowhere: JavaFinding = {
      tool: 'pmd',
      rule: ENUM_PREDICATE_RULE,
      path: ORDERS,
      identity: 'class',
    };
    const root = project({ [ORDERS]: orders('', '') });

    expect(withProjectEnumPredicates([gone, nowhere], root)).toEqual([]);
  });

  it('gets an empty message when it came without one', () => {
    const root = project({
      [ORDERS]: 'boolean a = s == State.OPEN || s == State.PAID;\n',
      'src/State.java': STATE,
    });
    const silent: JavaFinding = {
      tool: 'pmd',
      rule: ENUM_PREDICATE_RULE,
      path: ORDERS,
      identity: 'line 1',
      location: { column: 13 },
    };

    expect(withProjectEnumPredicates([silent], root)).toEqual([{ ...silent, message: '' }]);
  });
});
