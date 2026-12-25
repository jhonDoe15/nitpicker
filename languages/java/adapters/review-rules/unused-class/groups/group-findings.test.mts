import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../../shared/test-support/temp-projects.mts';
import { module, type Pair } from '../../test-support/test-only-modules.mts';
import { readCompleteProjects } from '../../test-only/test-only-classes.mts';
import { wholeBuild } from '../../whole-build/whole-build.mts';
import { ownText, unnamedGroups } from '../named-anywhere.mts';
import { readUnusedClassFindings } from '../unused-classes.mts';

const projectWith = useTempProjects('nitpicker-group-findings-');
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

it('only reports groups, and fails the run for a single class', () => {
  const ring = {
    Leaf: 'class Leaf { Twig next; }\n',
    Twig: 'class Twig { Leaf next; }\n',
    Alone: 'class Alone {}\n',
  };
  const found = findingsOf(ring, [
    ['shop.Leaf', 'shop.Twig'],
    ['shop.Twig', 'shop.Leaf'],
  ]);

  expect(
    Object.fromEntries(found.map(({ symbol, classification }) => [symbol, classification])),
  ).toEqual({
    'shop.Alone': 'enforceable',
    'shop.Leaf': 'descriptive',
    'shop.Twig': 'descriptive',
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
  const root = projectWith({ [`${MAIN}/Report.java`]: 'package shop;\nclass Report {}\n' });
  const projects = [module(root, '', { classes: ['shop.Report'], main: [], tests: [] })];
  const build = { ...wholeBuild(root, readCompleteProjects(projects)), texts: () => [] };
  const declarations = build.declarations();

  expect(unnamedGroups([declarations], build)).toEqual([declarations]);
});

it('takes a type that never closes up to the end of the file', () => {
  expect(ownText('class App {}\nclass Page { void run() {', 13)).toBe('class Page { void run() {');
});
