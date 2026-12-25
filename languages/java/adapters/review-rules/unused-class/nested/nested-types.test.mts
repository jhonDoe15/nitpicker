import { describe, expect, it } from 'vitest';
import { SHOP, useShopClasses } from '../../test-support/shop-classes.mts';
import { module, type Pair } from '../../test-support/test-only-modules.mts';
import { readCompleteProjects } from '../../test-only/test-only-classes.mts';
import { wholeBuild } from '../../whole-build/whole-build.mts';
import { nestedCandidates, unnamedNested } from './nested-types.mts';

const { projectWith, findingsOf } = useShopClasses('nitpicker-nested-types-');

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

describe('a call that lists the nested types of a class', () => {
  const PAGE = '  record Page(int at) {}';
  const LISTS =
    'class Lists {\n  Object[] of(Class<?> type) { return type.getDeclaredClasses(); }\n}\n';

  function found(more: Readonly<Record<string, string>>) {
    return symbolsOf(
      PAGE,
      Object.keys(more).map((name): Pair => ['shop.App', `shop.${name}`]),
      more,
    );
  }

  it.each<[string, Readonly<Record<string, string>>]>([
    ['the class', { Menu: 'class Menu {\n  Object all = Report.class.getClasses();\n}\n' }],
    [
      'a class that another file passes on',
      { Lists: LISTS, Menu: 'class Menu {\n  Object all = new Lists().of(Report.class);\n}\n' },
    ],
    [
      'an heir, which inherits its nested types',
      {
        Lists: LISTS,
        Heir: 'class Heir extends Report {}\n',
        Menu: 'class Menu {\n  Object all = new Lists().of(Heir.class);\n}\n',
      },
    ],
    [
      'the class of any object',
      {
        Menu: 'class Menu {\n  Object of(Object any) { return any.getClass().getClasses(); }\n}\n',
      },
    ],
    [
      'a class it gets as a function',
      {
        Menu: 'class Menu {\n  Object all = Stream.of(Report.class).map(Class::getDeclaredClasses);\n}\n',
      },
    ],
    [
      'the class of its heirs, held in a variable',
      {
        Base: 'class Base {\n  Object all() { Class<?> own = getClass(); return own.getDeclaredClasses(); }\n}\n',
        Middle: 'class Middle extends Base {}\n',
        Report: `class Report extends Middle {\n${PAGE}\n}\n`,
      },
    ],
    [
      'the class of its heirs, handed to another file',
      {
        Lists: LISTS,
        Base: 'class Base {\n  Object all = new Lists().of(this.getClass());\n}\n',
        Report: `class Report extends Base {\n${PAGE}\n}\n`,
      },
    ],
    [
      'the class of any object, handed on by another file',
      {
        Lists: LISTS,
        Menu: 'class Menu {\n  Object of(Object any) { return new Lists().of(any.getClass()); }\n}\n',
      },
    ],
    [
      'the class of any object, handed on as a function',
      {
        Lists: LISTS,
        Menu: 'class Menu {\n  Object all = Stream.of(1).map(Object::getClass).map(new Lists()::of);\n}\n',
      },
    ],
  ])('protects them when it names %s', (_reason, more) => {
    expect(found(more)).toEqual([]);
  });

  it.each<[string, Readonly<Record<string, string>>]>([
    [
      'another class',
      { Menu: 'class Menu {\n  Object all = Menu.class.getDeclaredClasses();\n}\n' },
    ],
    [
      'any class, and only a logger takes this one',
      {
        Lists: LISTS,
        Menu: 'class Menu {\n  Logger log = LoggerFactory.getLogger(Report.class);\n}\n',
      },
    ],
    [
      'any class, and objects are only asked for their own',
      {
        Lists: LISTS,
        Base: `class Base {
  Lists lists;
  Logger log = LoggerFactory.getLogger(getClass());
  String name = getClass().getSimpleName();
  boolean same(Object any) { return any != null && getClass() == any.getClass(); }
}
`,
        Report: `class Report extends Base {\n${PAGE}\n}\n`,
      },
    ],
    [
      'any class, and the class of an object goes to code that lists nothing',
      {
        Lists: LISTS,
        Menu: 'class Menu {\n  Object of(Object any) { return cache.get(any.getClass()); }\n}\n',
      },
    ],
    [
      'none, because it takes a value',
      { Menu: 'class Menu {\n  Object all = school.getClasses(1);\n}\n' },
    ],
  ])('does not protect them when it names %s', (_reason, more) => {
    expect(found(more)).toEqual(['shop.Report.Page']);
  });
});

it('never fails the run', () => {
  const files = { Report: 'class Report {\n  record Page(int at) {}\n}\n' };
  const found = findingsOf(files, [['shop.App', 'shop.Report']]);

  expect(found.map(({ symbol, classification }) => [symbol, classification])).toEqual([
    ['shop.Report.Page', 'descriptive'],
  ]);
});

it('judges a nested type whose file is not among the project texts, which hold no code', () => {
  const root = projectWith({
    [`${SHOP}/Report.java`]: 'package shop;\nclass Report {\n  record Page(int at) {}\n}\n',
  });
  const projects = [module(root, '', { classes: ['shop.Report'], main: [], tests: [] })];
  const notes = { file: 'notes.xml', named: '<shop/>' };
  const build = { ...wholeBuild(root, readCompleteProjects(projects)), texts: () => [notes] };

  expect(unnamedNested(nestedCandidates(build, build.declarations()), build)).toHaveLength(1);
});
