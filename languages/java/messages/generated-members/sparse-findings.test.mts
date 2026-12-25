import { describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../core/test-support/temporary-roots.mts';
import { MEMBER_CYCLE_RULE, SKIPPED_SUPER_RULE } from '../../catalog/rules/review-rule-names.mts';
import { withGeneratedMembers } from './generated-members.mts';

const project = temporaryProjectMaker('nitpicker-generated-sparse-');

const FILES = {
  'src/main/java/Base.java': 'public class Base {\n  private int id;\n}\n',
  'src/main/java/Child.java':
    '@lombok.Data\npublic class Child extends Base {\n  private int age;\n}\n',
  'src/main/java/Root.java': '@lombok.Data\npublic class Root extends Object {\n}\n',
};

function finding(rule: string, path: string, line: number | undefined) {
  return {
    tool: 'pmd',
    rule,
    path,
    message: 'This class extends a project class, which declares fields.',
    location: line === undefined ? undefined : { line },
  };
}

function messages(path: string, line: number | undefined, rule: string = SKIPPED_SUPER_RULE) {
  const projectRoot = project(FILES);
  return withGeneratedMembers([finding(rule, path, line)], { projectRoot }).map(
    ({ message }) => message,
  );
}

describe('generated-member findings on classes without a package', () => {
  it('names the superclass that declares the fields', () => {
    expect(messages('src/main/java/Child.java', 2)).toEqual([
      'This class extends Base, which declares fields.',
    ]);
  });

  it.each([
    ['whose file is not a main source', 'src/main/java/Gone.java', 2],
    ['that names no line', 'src/main/java/Child.java', undefined],
    ['whose superclass is not in the project', 'src/main/java/Root.java', 2],
  ])('drops one %s', (_case, path, line) => {
    expect(messages(path, line)).toEqual([]);
  });

  it('drops a cycle finding that names no column and closes no cycle', () => {
    expect(messages('src/main/java/Child.java', 3, MEMBER_CYCLE_RULE)).toEqual([]);
  });
});
