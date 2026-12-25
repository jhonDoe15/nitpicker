import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../../shared/test-support/temp-projects.mts';
import { module, type Pair } from '../../test-support/test-only-modules.mts';
import { readCompleteProjects } from '../../test-only/test-only-classes.mts';
import { wholeBuild } from '../../whole-build/whole-build.mts';
import { readUnusedClassFindings } from '../unused-classes.mts';
import { nestedCandidates, unnamedNested } from './nested-types.mts';

const projectWith = useTempProjects('nitpicker-nested-types-');
const MAIN = 'src/main/java/shop';
const APP = 'class App {\n  public static void main(String[] args) {}\n}\n';

function findingsOf(files: Readonly<Record<string, string>>, main: readonly Pair[]) {
  const sources = Object.entries({ App: APP, ...files }).map(([name, body]): [string, string] => [
    `${MAIN}/${name}.java`,
    `package shop;\n${body}`,
  ]);
  const root = projectWith(Object.fromEntries(sources));
  const declared = ['App', ...Object.keys(files)].map((name) => `shop.${name}`);
  const classes = [...new Set([...declared, ...main.flat()])];
  const projects = [module(root, '', { classes, main, tests: [] })];
  return readUnusedClassFindings(wholeBuild(root, readCompleteProjects(projects)), {
    projects,
    unseenModules: false,
  });
}

function symbolsOf(body: string, main: readonly Pair[] = [], more = {}) {
  const files = { Report: `class Report {\n${body}\n}\n`, ...more };
  return findingsOf(files, [['shop.App', 'shop.Report'], ...main]).map(({ symbol }) => symbol);
}

describe('a type inside another', () => {
  it('is one finding with everything inside it', () => {
    expect(symbolsOf('  static class Page {\n    record Line(int at) {}\n  }')).toEqual([
      'shop.Report.Page',
    ]);
  });

  it('is judged on its own when the type around it is used', () => {
    expect(
      symbolsOf('  static class Page {\n    record Line(int at) {}\n  }\n  Page first;'),
    ).toEqual(['shop.Report.Page.Line']);
  });

  it('is found in a file with braces that do not match', () => {
    expect(symbolsOf('  record Page(int at) {}\n}\n}\n}\nclass Extra {')).toEqual([
      'shop.Report.Page',
    ]);
  });

  it('is reported when only its own body names it', () => {
    expect(symbolsOf('  static class Page {\n    Page next;\n  }')).toEqual(['shop.Report.Page']);
  });

  it('is reported when another class has a nested type of the same name', () => {
    const more = { Menu: 'class Menu {\n  record Page(int at) {}\n  Page first;\n}\n' };

    expect(symbolsOf('  record Page(int number) {}', [['shop.App', 'shop.Menu']], more)).toEqual([
      'shop.Report.Page',
    ]);
  });

  it.each<[string, string, readonly Pair[], Readonly<Record<string, string>>]>([
    ['it is private, which another rule reports', '  private record Page(int at) {}', [], {}],
    ['a tool makes a builder of it', '  static class PageBuilder {}', [], {}],
    ['a tool makes it for the fields', '  static class Fields {}', [], {}],
    ['it is declared inside a method', '  void run() {\n    record Page(int at) {}\n  }', [], {}],
    [
      'a type inside it is used',
      '  static class Page {\n    record Line(int at) {}\n  }',
      [
        ['shop.App', 'shop.Report$Page$Line'],
        ['shop.App', 'shop.Report'],
      ],
      {},
    ],
    [
      'code goes through all nested types',
      '  record Page(int at) {}\n  Class<?>[] all = Report.class.getDeclaredClasses();',
      [],
      {},
    ],
    [
      'another file only takes a constant of it, which the compiler copies',
      '  static class Page {\n    static final int SIZE = 4;\n  }',
      [['shop.App', 'shop.Menu']],
      { Menu: 'class Menu {\n  int size = Report.Page.SIZE;\n}\n' },
    ],
    [
      'a class two levels below takes a constant of it',
      '  static class Page {\n    static final int SIZE = 4;\n  }',
      [
        ['shop.App', 'shop.Menu'],
        ['shop.App', 'shop.Middle'],
      ],
      {
        Middle: 'class Middle extends Report {}\n',
        Menu: 'class Menu extends Middle {\n  int size = Page.SIZE;\n}\n',
      },
    ],
    [
      'its name is put together from a text',
      '  static class Page {}',
      [['shop.App', 'shop.Menu']],
      {
        Menu: 'class Menu {\n  Object at(String name) { return find("shop.Report$" + name); }\n}\n',
      },
    ],
    [
      'its name is put together from the class around it',
      '  static class Page {}',
      [['shop.App', 'shop.Menu']],
      {
        Menu: 'class Menu {\n  Object at(String name) { return find(Report.class.getName() + "$" + name); }\n}\n',
      },
    ],
  ])('is left alone when %s', (_reason, body, main, more) => {
    expect(symbolsOf(body, main, more)).toEqual([]);
  });
});

it('never fails the run', () => {
  const files = { Report: 'class Report {\n  record Page(int at) {}\n}\n' };
  const found = findingsOf(files, [['shop.App', 'shop.Report']]);

  expect(found.map(({ symbol, classification }) => [symbol, classification])).toEqual([
    ['shop.Report.Page', 'descriptive'],
  ]);
});

it('judges a nested type whose file is not among the project texts', () => {
  const root = projectWith({
    [`${MAIN}/Report.java`]: 'package shop;\nclass Report {\n  record Page(int at) {}\n}\n',
  });
  const projects = [module(root, '', { classes: ['shop.Report'], main: [], tests: [] })];
  const build = { ...wholeBuild(root, readCompleteProjects(projects)), texts: () => [] };

  expect(unnamedNested(nestedCandidates(build, build.declarations()), build)).toHaveLength(1);
});
