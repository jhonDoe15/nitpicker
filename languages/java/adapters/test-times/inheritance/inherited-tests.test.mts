import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { inheritedMethod } from '../inherited-tests.mts';
import { qualifiedName, sourceOfType } from '../integration-tests.mts';

const projectWith = useTempProjects('nitpicker-inherited-tests-');
const locate = (directory: string, name: string): string => path.posix.join(directory, name);

function chainOf(levels: number): Record<string, string> {
  return Object.fromEntries(
    Array.from({ length: levels }, (_, index) => {
      const level = index + 1;
      const body = level === levels ? '  @Test\n  void runs() {}\n' : '';
      const parent = level === levels ? '' : ` extends Level${String(level + 1)}`;
      return [
        `shop/Level${String(level)}.java`,
        `package shop;\n\nabstract class Level${String(level)}${parent} {\n${body}}\n`,
      ];
    }),
  );
}

function declaringClass(levels: number): string | undefined {
  const projectRoot = projectWith(chainOf(levels));
  return inheritedMethod({
    text: 'package shop;\n\nclass CartTest extends Level1 {}\n',
    testCase: { className: 'shop.CartTest', name: 'runs()' },
    locate,
    projectRoot,
  })?.className;
}

describe('inheritedMethod', () => {
  it('follows at most ten classes up to the one that declares the test', () => {
    expect([declaringClass(10), declaringClass(11)]).toEqual(['shop.Level10', undefined]);
  });
});

describe('the source of a referenced type', () => {
  it('takes a name written in full as it is', () => {
    expect(qualifiedName('package shop;', 'fixtures.Base')).toBe('fixtures.Base');
  });

  it('gives none for a located file that does not exist', () => {
    expect(sourceOfType(locate, projectWith({}), 'shop.Gone')).toBeUndefined();
  });
});
