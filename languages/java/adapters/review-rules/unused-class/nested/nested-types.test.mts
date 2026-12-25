import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../../shared/test-support/temp-projects.mts';
import { module, type Pair } from '../../test-support/test-only-modules.mts';
import { readCompleteProjects } from '../../test-only/test-only-classes.mts';
import { wholeBuild } from '../../whole-build/whole-build.mts';
import { ownText, unnamedGroups } from '../named-anywhere.mts';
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

it('only reports groups and nested types, and fails the run for a single class', () => {
  const ring = {
    Leaf: 'class Leaf { Twig next; }\n',
    Twig: 'class Twig { Leaf next; }\n',
    Alone: 'class Alone {}\n',
    Report: 'class Report {\n  record Page(int at) {}\n}\n',
  };
  const found = findingsOf(ring, [
    ['shop.Leaf', 'shop.Twig'],
    ['shop.Twig', 'shop.Leaf'],
    ['shop.App', 'shop.Report'],
  ]);

  expect(
    Object.fromEntries(found.map(({ symbol, classification }) => [symbol, classification])),
  ).toEqual({
    'shop.Alone': 'enforceable',
    'shop.Leaf': 'descriptive',
    'shop.Twig': 'descriptive',
    'shop.Report.Page': 'descriptive',
  });
});

function unusedMessage(name: string, users: string, others: string) {
  return (
    `Class shop.${name} is not used: ${users}, and ${others}. ⟦Delete these classes together.⟧ ` +
    'Code outside this build is not seen. If this is intended, add ' +
    `{"rule":"coupling/unused-class","paths":["${MAIN}/${name}.java"],"reason":"..."} ` +
    'to "exceptions" in nitpicker.config.json.'
  );
}

describe('the text of a group of classes', () => {
  function ring(names: readonly string[]) {
    const next = (index: number) => names[(index + 1) % names.length] ?? '';
    const files = Object.fromEntries(
      names.map((name, index) => [name, `class ${name} { ${next(index)} next; }\n`]),
    );
    const main = names.map((name, index): Pair => [`shop.${name}`, `shop.${next(index)}`]);
    return findingsOf(files, main);
  }

  it('names the class that uses each and the others', () => {
    const [first] = ring(['One', 'Two', 'Six']);

    expect(first?.['symbol']).toBe('shop.One');
    expect(first?.message).toBe(
      unusedMessage(
        'One',
        'only shop.Six uses it',
        'nothing outside this group uses shop.Six and shop.Two',
      ),
    );
  });

  it('names every class that uses one of them', () => {
    const files = {
      One: 'class One { Two next; Six last; }\n',
      Two: 'class Two { Six next; }\n',
      Six: 'class Six { One next; }\n',
    };
    const found = findingsOf(files, [
      ['shop.One', 'shop.Two'],
      ['shop.One', 'shop.Six'],
      ['shop.Two', 'shop.Six'],
      ['shop.Six', 'shop.One'],
    ]);

    expect(found.find(({ symbol }) => symbol === 'shop.Six')?.message).toBe(
      unusedMessage(
        'Six',
        'only shop.One and shop.Two use it',
        'nothing outside this group uses shop.One and shop.Two',
      ),
    );
  });

  it('shortens a long list', () => {
    const [first] = ring(['A1', 'A2', 'A3', 'A4', 'A5', 'A6']);

    expect(first?.message).toBe(
      unusedMessage(
        'A1',
        'only shop.A6 uses it',
        'nothing outside this group uses shop.A2, shop.A3, shop.A4 and 2 more',
      ),
    );
  });
});

describe('classes of a group in one file', () => {
  const main: Pair[] = [
    ['shop.Leaf', 'shop.Twig'],
    ['shop.Twig', 'shop.Leaf'],
  ];
  const both = 'class Leaf {\n  Twig next;\n}\nclass Twig {\n  Leaf next;\n}\n';

  it('are reported', () => {
    expect(findingsOf({ Leaf: both }, main).map(({ symbol }) => symbol)).toEqual([
      'shop.Leaf',
      'shop.Twig',
    ]);
  });

  it('are left alone when a third class of the file names one', () => {
    const third = `${both}class Root {\n  Leaf first;\n}\n`;
    const used: Pair[] = [...main, ['shop.App', 'shop.Root']];

    expect(findingsOf({ Leaf: third }, used)).toEqual([]);
  });
});

it('judges a class whose file is not among the project texts', () => {
  const root = projectWith({
    [`${MAIN}/Report.java`]: 'package shop;\nclass Report {\n  record Page(int at) {}\n}\n',
  });
  const projects = [module(root, '', { classes: ['shop.Report'], main: [], tests: [] })];
  const build = { ...wholeBuild(root, readCompleteProjects(projects)), texts: () => [] };
  const declarations = build.declarations();

  expect(unnamedGroups([declarations], build)).toEqual([declarations]);
  expect(unnamedNested(nestedCandidates(build, declarations), build)).toHaveLength(1);
});

it('takes a type that never closes up to the end of the file', () => {
  expect(ownText('class App {}\nclass Page { void run() {', 13)).toBe('class Page { void run() {');
});
