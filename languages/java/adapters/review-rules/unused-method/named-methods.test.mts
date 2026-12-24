import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { unnamedMethods } from './named-methods.mts';

const projectWith = useTempProjects('nitpicker-named-methods-');
const FILE = 'core/src/main/java/app/Shop.java';
const METHOD = { owner: 'Shop', method: 'stale', file: FILE, isTested: false };

function isReported(files: Readonly<Record<string, string>>, method = METHOD): boolean {
  const projectRoot = projectWith({
    [FILE]: 'class Shop { void stale() { other.stale(); } }',
    ...files,
  });
  return unnamedMethods(projectRoot, [method]).length === 1;
}

describe('unnamedMethods', () => {
  it('keeps a method that only its own file names', () => {
    expect(isReported({})).toBe(true);
  });

  it.each([
    ['a call in a source the build does not compile', 'samples/Demo.java', 'new Shop().stale();'],
    ['a call with type arguments', 'samples/Demo.kt', 'Shop().stale<String>(1)'],
    ['a method reference', 'samples/Demo.java', 'Shop shop; run(shop::stale);'],
    ['a template outside the resources', 'web/src/main/webapp/shop.jsp', '${shop.stale()}'],
    ['a page of a web application', 'web/src/main/webapp/shop.html', '${shop.stale()}'],
    ['a project file that names both', 'native/shop.c', 'call(env, "app/Shop", "stale");'],
  ])('drops a method named by %s', (_name, file, text) => {
    expect(isReported({ [file]: text })).toBe(false);
  });

  it.each([
    ['a comment', 'samples/Demo.java', 'Shop shop; // stale()'],
    ['a file that does not name the class', 'samples/Demo.java', 'food.stale();'],
    ['a script that does not name the class', 'scripts/run.sh', 'echo stale'],
    ['a document', 'docs/shop.md', 'Shop.stale()'],
  ])('keeps a method named only by %s', (_name, file, text) => {
    expect(isReported({ [file]: text })).toBe(true);
  });

  it('expects a test to name a method that only tests call', () => {
    const files = { 'core/src/test/java/app/ShopTest.java': 'new Shop().stale();' };

    expect(isReported(files, { ...METHOD, isTested: true })).toBe(true);
    expect(isReported(files)).toBe(false);
  });
});
