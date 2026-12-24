import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { javaPolicyOf } from '../../typed/java-values.mts';
import { projectWideReport } from '../../../builds/project-wide.mts';
import { otherLanguageFiles } from './other-language-files.mts';

const temporary = temporaryRootMaker('nitpicker-other-languages-');
const REPORT = 'other-language-classes.txt';

type Module = {
  readonly qualifier: string;
  readonly sourceRoots: readonly string[];
  readonly reports: Readonly<Record<string, readonly string[]>>;
};

function write(root: string, file: string, lines: readonly string[] = []): void {
  mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
  writeFileSync(path.join(root, file), lines.map((line) => `${line}\n`).join(''));
}

function projectWith(sources: readonly string[], modules: readonly Module[]) {
  const root = temporary();
  for (const source of sources) {
    write(root, source);
  }
  const projects = modules.map(({ qualifier, sourceRoots, reports }) => {
    const reportDir = path.posix.join(qualifier, 'build/nitpicker');
    for (const [name, lines] of Object.entries(reports)) {
      write(root, `${reportDir}/${name}`, lines);
    }
    return { reportRoot: path.join(root, reportDir), qualifier, sourceRoots };
  });
  return { root, projects };
}

function filesOf(sources: readonly string[], modules: readonly Module[]) {
  const { root, projects } = projectWith(sources, modules);
  return Object.fromEntries(otherLanguageFiles(root, projects));
}

function rootModule(...classes: string[]): Module {
  return { qualifier: '', sourceRoots: ['src/main/java'], reports: { [REPORT]: classes } };
}

describe('otherLanguageFiles', () => {
  it('finds Groovy and Scala files in the source folders of the module', () => {
    expect(
      filesOf(
        [
          'src/main/groovy/demo/Entry.groovy',
          'src/test/groovy/demo/Entry.groovy',
          'src/main/scala/demo/Prices.scala',
          'src/main/java/demo/Script.groovy',
          'elsewhere/demo/Lost.groovy',
        ],
        [
          rootModule(
            'demo.Entry -> Entry.groovy',
            'demo.Rates -> Prices.scala',
            'demo.Script -> Script.groovy',
            'demo.Lost -> Lost.groovy',
          ),
        ],
      ),
    ).toEqual({
      'demo.Entry': 'src/main/groovy/demo/Entry.groovy',
      'demo.Rates': 'src/main/scala/demo/Prices.scala',
      'demo.Script': 'src/main/java/demo/Script.groovy',
      'demo.Lost': undefined,
    });
  });

  it('finds a Scala file whose folders leave out the common package', () => {
    expect(
      filesOf(
        ['src/main/scala/orders/Entry.scala', 'src/main/scala/bills/Entry.scala'],
        [rootModule('com.acme.orders.Entry -> Entry.scala', 'com.acme.users.Entry -> Entry.scala')],
      ),
    ).toEqual({
      'com.acme.orders.Entry': 'src/main/scala/orders/Entry.scala',
      'com.acme.users.Entry': undefined,
    });
  });

  it('takes the file with the longest matching folder, whatever the order they are listed in', () => {
    const lines = ['com.acme.orders.Entry -> Entry.scala', 'com.acme.bills.Item -> Item.scala'];

    expect(
      filesOf(
        [
          'src/check/scala/orders/Entry.scala',
          'src/main/scala/com/acme/orders/Entry.scala',
          'src/test/scala/acme/orders/Entry.scala',
          'src/check/scala/com/acme/bills/Item.scala',
          'src/main/scala/bills/Item.scala',
        ],
        [rootModule(...lines)],
      ),
    ).toEqual({
      'com.acme.orders.Entry': 'src/main/scala/com/acme/orders/Entry.scala',
      'com.acme.bills.Item': 'src/check/scala/com/acme/bills/Item.scala',
    });
  });

  it('keeps to the module that compiled the class', () => {
    const reports = { [REPORT]: ['demo.Entry -> Entry.groovy'] };
    expect(
      filesOf(
        ['app/src/main/groovy/demo/Entry.groovy', 'libs/core/src/main/groovy/demo/Entry.groovy'],
        [
          { qualifier: 'app', sourceRoots: ['app/src/main/java'], reports },
          { qualifier: 'libs/core', sourceRoots: [], reports },
          { qualifier: 'web', sourceRoots: ['web/src/main/java'], reports },
          { qualifier: 'java-only', sourceRoots: [], reports: {} },
        ],
      ),
    ).toEqual({
      'app/demo.Entry': 'app/src/main/groovy/demo/Entry.groovy',
      'libs/core/demo.Entry': 'libs/core/src/main/groovy/demo/Entry.groovy',
      'web/demo.Entry': undefined,
    });
  });
});

function couplingPaths(sources: readonly string[], modules: readonly Module[]): string[] {
  const { root, projects } = projectWith(sources, modules);
  const { findings } = projectWideReport(root, {
    projects,
    mergedRoot: path.join(root, 'merged'),
    manifest: { sourceRoots: modules.flatMap(({ sourceRoots }) => sourceRoots) },
    kotlin: false,
    policy: javaPolicyOf({}),
  });
  const paths = findings
    .filter(({ rule }) => rule === 'module-coupling' || rule === 'package-cycle')
    .map((finding) => `${finding.rule} ${finding.path}`);
  return [...new Set(paths)].toSorted();
}

describe('coupling findings on Groovy classes', () => {
  const SOURCES = ['src/main/groovy/demo/Entry.groovy', 'src/main/java/bills/Bill.java'];
  const REPORTS = {
    'jdeps-classes.txt': ['bills.Bill', 'demo.Away', 'demo.Entry', 'demo.Entry$_run_closure1'],
    'jdeps.txt': [
      '   demo.Entry -> bills.Bill',
      '   bills.Bill -> demo.Entry',
      '   demo.Away -> bills.Bill',
    ],
    [REPORT]: ['demo.Away -> Away.groovy', 'demo.Entry -> Entry.groovy'],
  };
  const FOUND = [
    'module-coupling src/main/groovy/demo/Entry.groovy',
    'module-coupling src/main/java/bills/Bill.java',
    'package-cycle src/main/groovy/demo/Entry.groovy',
    'package-cycle src/main/java/bills/Bill.java',
  ];

  it('point at the Groovy file and leave a class without a file out', () => {
    expect(
      couplingPaths(SOURCES, [{ qualifier: '', sourceRoots: ['src/main/java'], reports: REPORTS }]),
    ).toEqual(FOUND);
  });

  it('do the same when several modules are merged', () => {
    expect(
      couplingPaths(
        SOURCES.map((file) => `app/${file}`),
        [
          { qualifier: 'app', sourceRoots: ['app/src/main/java'], reports: REPORTS },
          {
            qualifier: 'lib',
            sourceRoots: ['lib/src/main/java'],
            reports: { 'jdeps-classes.txt': [], 'jdeps.txt': [] },
          },
        ],
      ),
    ).toEqual(FOUND.map((row) => row.replace('src/', 'app/src/')));
  });
});
