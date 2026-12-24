import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { module, summary } from '../test-support/test-only-modules.mts';
import { readCompleteProjects } from '../test-only/test-only-classes.mts';
import { readDuplicateClassFindings } from './duplicate-classes.mts';

const projectWith = useTempProjects('nitpicker-duplicate-class-');
const MONEY = 'src/main/java/shop/Money.java';
const TEXT = 'package shop;\n\npublic class Money {}\n';

type Written = {
  readonly classes?: readonly string[];
  readonly runtimeModules?: readonly string[] | undefined;
};

function found(
  modules: Readonly<Record<string, Written>>,
  files: Readonly<Record<string, string>> = {
    [`lib/${MONEY}`]: TEXT,
    [`old/${MONEY}`]: TEXT,
  },
  roots: Readonly<Record<string, string>> = {},
) {
  const root = projectWith(files);
  const projects = Object.entries(modules).map(([name, { classes = [], runtimeModules }]) => {
    const project = module(root, name, { classes });
    writeFiles(project.reportRoot, { 'manifest.json': JSON.stringify({ runtimeModules }) });
    const shared = roots[name];
    return shared === undefined ? project : { ...project, sourceRoots: [shared] };
  });
  return readDuplicateClassFindings(root, readCompleteProjects(projects));
}

const COPIES = {
  lib: { classes: ['shop.Money'] },
  old: { classes: ['shop.Money', 'shop.Money$A'] },
};

function message(other: string, runner: string, at: string): string {
  return `Class shop.Money is also declared in ${other}, and the runtime class path of ${runner} holds both modules. Only one copy is loaded. Keep one copy and let the other module depend on it. If this is intended, add {"rule":"coupling/duplicate-class","paths":["${path.posix.join(at, MONEY)}"],"reason":"..."} to "exceptions" in nitpicker.config.json.`;
}

describe('duplicate classes', () => {
  it('reports the copy that comes later on a runtime class path', () => {
    const findings = found({ app: { runtimeModules: ['lib', 'old'] }, ...COPIES });

    expect(summary(findings)).toEqual([`old/${MONEY}:3 class:shop.Money`]);
    expect(findings[0]?.message).toBe(message('lib', 'app', 'old'));
  });

  it('reports the copy of the module that runs when it also depends on the other one', () => {
    const findings = found({ lib: { ...COPIES.lib, runtimeModules: ['old'] }, old: COPIES.old });

    expect(summary(findings)).toEqual([`lib/${MONEY}:3 class:shop.Money`]);
    expect(findings[0]?.message).toBe(message('old', 'lib', 'lib'));
  });

  it('lists the classes by file, and names the root module', () => {
    const classes = ['shop.Money', 'shop.Coin'];
    const coin = 'src/main/java/shop/Coin.java';
    const findings = found(
      { '': { classes, runtimeModules: ['lib'] }, lib: { classes } },
      {
        [MONEY]: TEXT,
        [`lib/${MONEY}`]: TEXT,
        [coin]: TEXT.replace('Money', 'Coin'),
        [`lib/${coin}`]: TEXT.replace('Money', 'Coin'),
      },
    );

    expect(summary(findings)).toEqual([`${coin}:3 class:shop.Coin`, `${MONEY}:3 class:shop.Money`]);
    expect(findings[1]?.message).toBe(message('lib', 'the root module', ''));
  });

  it('reports a class once when several modules run both copies', () => {
    const both = { runtimeModules: ['old', 'lib'] };

    expect(summary(found({ app: both, batch: both, ...COPIES }))).toEqual([
      `lib/${MONEY}:3 class:shop.Money`,
    ]);
  });

  it('is silent when no class path holds both, or it is not known', () => {
    expect(
      found({ app: { runtimeModules: ['lib'] }, batch: { runtimeModules: ['old'] }, ...COPIES }),
    ).toEqual([]);
    expect(found({ app: {}, ...COPIES })).toEqual([]);
  });

  it('reports the written copy of a class that the other module generates, and none when both do', () => {
    const app = { runtimeModules: ['lib', 'old'] };
    const findings = found({ app, ...COPIES }, { [`lib/${MONEY}`]: TEXT });

    expect(summary(findings)).toEqual([`lib/${MONEY}:3 class:shop.Money`]);
    expect(findings[0]?.message).toBe(message('old', 'app', 'lib'));
    expect(found({ app, ...COPIES }, { 'README.md': '' })).toEqual([]);
  });

  it('is silent when both modules compile the same file', () => {
    const shared = path.posix.dirname(path.posix.dirname(`shared/${MONEY}`));

    expect(
      found(
        { app: { runtimeModules: ['lib', 'old'] }, ...COPIES },
        { [`shared/${MONEY}`]: TEXT },
        { lib: shared, old: shared },
      ),
    ).toEqual([]);
  });

  it('reports one pair at a time when three modules declare the class', () => {
    const app = { runtimeModules: ['lib', 'old', 'older'] };

    expect(summary(found({ app, ...COPIES, older: COPIES.lib }))).toEqual([
      `old/${MONEY}:3 class:shop.Money`,
    ]);
  });

  it('is silent for package and module descriptors', () => {
    const descriptors = { classes: ['shop.package-info', 'module-info'] };
    const files = Object.fromEntries(
      ['lib', 'old'].flatMap((name) => [
        [`${name}/src/main/java/shop/package-info.java`, 'package shop;\n'],
        [`${name}/src/main/java/module-info.java`, `module ${name} {}\n`],
      ]),
    );

    expect(
      found({ app: { runtimeModules: ['lib', 'old'] }, lib: descriptors, old: descriptors }, files),
    ).toEqual([]);
  });
});
