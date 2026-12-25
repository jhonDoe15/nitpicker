import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { module, summary, type Pair } from '../test-support/test-only-modules.mts';
import { readCompleteProjects } from '../test-only/test-only-classes.mts';
import { wholeBuild } from '../whole-build/whole-build.mts';
import { readUnusedClassFindings } from './unused-classes.mts';

const projectWith = useTempProjects('nitpicker-unused-groups-');
const MAIN = 'src/main/java/shop';
const APP = `package shop;

class App {
  public static void main(String[] args) {}
}
`;

type Shop = {
  readonly files: Readonly<Record<string, string>>;
  readonly main: readonly Pair[];
  readonly tests?: readonly Pair[];
};

function findingsOf({ files, main, tests = [] }: Shop) {
  const sources = Object.entries(files).map(([name, body]): [string, string] => [
    `${MAIN}/${name}.java`,
    `package shop;\n${body}`,
  ]);
  const root = projectWith({ [`${MAIN}/App.java`]: APP, ...Object.fromEntries(sources) });
  const named = [...main, ...tests].flat().filter((name) => !name.endsWith('Test'));
  const declared = Object.keys(files).map((name) => `shop.${name}`);
  const classes = [...new Set(['shop.App', ...declared, ...named])];
  const projects = [module(root, '', { classes, main, tests })];
  return readUnusedClassFindings(wholeBuild(root, readCompleteProjects(projects)), {
    projects,
    unseenModules: false,
  });
}

const LEAF = 'class Leaf {\n  int walk(int depth) { return new Tree().walk(depth); }\n}\n';
const TREE = 'class Tree {\n  int walk(int depth) { return new Leaf().walk(depth); }\n}\n';
const ISLAND: Shop = {
  files: { Leaf: LEAF, Tree: TREE },
  main: [
    ['shop.Leaf', 'shop.Tree'],
    ['shop.Tree', 'shop.Leaf'],
  ],
};

function unusedMessage(name: string, user: string) {
  return (
    `Class shop.${name} is not used: only shop.${user} uses it, and nothing uses shop.${user} otherwise. ` +
    `⟦Delete these classes together.⟧ ` +
    'Code outside this build is not seen. If this is intended, add ' +
    `{"rule":"coupling/unused-class","paths":["${MAIN}/${name}.java"],"reason":"..."} ` +
    'to "exceptions" in nitpicker.config.json.'
  );
}

describe('classes that only use each other', () => {
  it('are reported, each with the class that uses it', () => {
    const findings = findingsOf(ISLAND);

    expect(summary(findings)).toEqual([
      `${MAIN}/Leaf.java:2 class:shop.Leaf`,
      `${MAIN}/Tree.java:2 class:shop.Tree`,
    ]);
    expect(findings[0]?.message).toBe(unusedMessage('Leaf', 'Tree'));
    expect(findings[1]?.message).toBe(unusedMessage('Tree', 'Leaf'));
  });

  it('are reported as a ring of three', () => {
    const found = findingsOf({
      files: {
        One: 'class One { Two next; }\n',
        Two: 'class Two { Three next; }\n',
        Three: 'class Three { One next; }\n',
      },
      main: [
        ['shop.One', 'shop.Two'],
        ['shop.Two', 'shop.Three'],
        ['shop.Three', 'shop.One'],
      ],
    });

    expect(found.map(({ symbol }) => symbol)).toEqual(['shop.One', 'shop.Three', 'shop.Two']);
  });

  it('are left alone when one of them is used', () => {
    expect(findingsOf({ ...ISLAND, main: [...ISLAND.main, ['shop.App', 'shop.Leaf']] })).toEqual(
      [],
    );
  });

  it('are left alone when a test uses one of them', () => {
    expect(findingsOf({ ...ISLAND, tests: [['shop.TreeTest', 'shop.Tree']] })).toEqual([]);
  });

  it('are left alone when a framework may create one of them', () => {
    const files = { Leaf: `@Component\n${LEAF}`, Tree: TREE };

    expect(findingsOf({ ...ISLAND, files })).toEqual([]);
  });

  it('are left alone when a text of the project names one of them', () => {
    const files = { Leaf: LEAF, Tree: TREE, Names: 'class Names { String of = "shop.Leaf"; }\n' };
    const main: Pair[] = [...ISLAND.main, ['shop.App', 'shop.Names']];

    expect(findingsOf({ files, main })).toEqual([]);
  });

  it('do not make a class reported that a dead class uses once', () => {
    const files = { ...ISLAND.files, Twig: 'class Twig {}\n' };
    const found = findingsOf({ files, main: [...ISLAND.main, ['shop.Leaf', 'shop.Twig']] });

    expect(found.map(({ symbol }) => symbol)).toEqual(['shop.Leaf', 'shop.Tree']);
  });
});
