import type { MavenModule } from '../../maven/typed/maven-values.mts';
import { mavenModule } from '../../maven/test-support/maven-module.mts';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import type { EngineLaunch } from '../../../../shared/engine/engine-run.mts';
import { parseJson } from '../../../../shared/values/readers.mts';
import { startGradleIndex } from './gradle-index.mts';
import { moduleOf } from '../gradle-answer/read-answer.mts';
import { answeredModuleFields } from '../gradle-answer/test-support/gradle-files.mts';
import { startMavenIndex } from './maven-index.mts';
import { settledByIndex } from './settle.mts';
import { INDEX_REPORT, startIndexBuild } from './index-run.mts';

type Sent = {
  readonly runs: { requests: string[]; plan: string }[];
  status: number;
  waits: number;
};
const sent: Sent = { runs: [], status: 0, waits: 0 };

const engine: EngineLaunch = (argumentList) => {
  const inbox = argumentList.at(-1) ?? '';
  const names = readdirSync(inbox).sort();
  sent.runs.push({
    requests: names
      .filter((name) => name.endsWith('.index-module.json'))
      .map((name) => readFileSync(path.join(inbox, name), 'utf8')),
    plan: readFileSync(path.join(inbox, 'finish'), 'utf8'),
  });
  return () => {
    sent.waits += 1;
    return { status: sent.status, stdout: '', stderr: 'broken' };
  };
};

const projectWith = useTempProjects('nitpicker-build-index-');

function environmentIn(root: string): Record<string, string> {
  return { NITPICKER_ENGINE: path.join(root, 'engine') };
}

const sentRequests = (): unknown[] => sent.runs.flatMap((run) => run.requests.map(parseJson));
const sentPlans = (): unknown[] => sent.runs.map((run) => parseJson(run.plan));

beforeEach(() => {
  sent.runs.length = 0;
  sent.status = 0;
  sent.waits = 0;
});

describe('startIndexBuild', () => {
  const module = (root: string) => ({
    id: ':app',
    needs: [':lib'],
    published: false,
    sets: [
      {
        role: 'main' as const,
        classes: [path.join(root, 'classes'), path.join(root, 'absent')],
        sources: [path.join(root, 'src'), path.join(root, 'src')],
        generated: [path.join(root, 'absent')],
      },
    ],
    resources: [path.join(root, 'absent')],
  });

  it('sends only folders that exist, and the plan with every module', () => {
    const root = projectWith({ engine: '', 'classes/A.class': '', 'src/A.java': '' });
    const report = path.join(root, 'out/build-index.json');
    const planned = [
      { id: ':lib', needs: [] },
      { id: ':app', needs: [':lib'] },
    ];

    startIndexBuild({ planned, modules: [module(root)], report }, environmentIn(root), engine)();

    expect(sentRequests()).toEqual([
      {
        id: ':app',
        needs: [':lib'],
        published: false,
        sets: [
          {
            role: 'main',
            classes: [path.join(root, 'classes')],
            sources: [path.join(root, 'src')],
            generated: [],
          },
        ],
        resources: [],
      },
    ]);
    expect(sentPlans()).toEqual([{ modules: planned, report }]);
    expect(existsSync(path.dirname(report))).toBe(true);
  });

  it.each([
    ['there is no engine', { NITPICKER_ENGINE: 'off' }],
    ['engine sessions are off', { NITPICKER_NO_ENGINE_SESSIONS: '1' }],
  ])('runs nothing and removes an old report when %s', (_name, extra) => {
    const root = projectWith({ engine: '', [INDEX_REPORT]: '{}' });
    const report = path.join(root, INDEX_REPORT);

    startIndexBuild(
      { planned: [], modules: [module(root)], report },
      { ...environmentIn(root), ...extra },
      engine,
    )();

    expect(sent.runs).toEqual([]);
    expect(existsSync(report)).toBe(false);
  });

  it('warns when the engine does not write the index', () => {
    const root = projectWith({ engine: '' });
    const warning = vi.spyOn(process, 'emitWarning').mockImplementation(() => undefined);
    sent.status = 2;

    startIndexBuild(
      { planned: [], modules: [module(root)], report: path.join(root, 'r.json') },
      environmentIn(root),
      engine,
    )();

    expect(warning).toHaveBeenCalledWith('the build index was not written: broken');
    warning.mockRestore();
  });
});

describe('startGradleIndex', () => {
  it('warns instead of failing the run on a plan it cannot read', () => {
    const root = projectWith({ engine: '', 'index-plan.json': 'no json' });
    const warning = vi.spyOn(process, 'emitWarning').mockImplementation(() => undefined);

    startGradleIndex(root, environmentIn(root), engine)();

    expect(warning).toHaveBeenCalledOnce();
    warning.mockRestore();
  });

  it('sends the modules that compiled and plans every module', () => {
    const root = projectWith({ engine: '', 'lib/.keep': '', 'app/.keep': '' });
    const lib = path.join(root, 'lib');
    const written = {
      published: true,
      sets: [{ role: 'test', classes: [], sources: [lib], generated: [] }],
      resources: [lib],
    };
    writeFileSync(path.join(lib, 'index-module.json'), JSON.stringify(written));
    const plan = [
      { id: ':lib', needs: [], report: lib },
      { id: ':app', needs: [':lib'], report: path.join(root, 'app') },
      { id: 'included:tools', needs: [':lib'] },
    ];
    writeFileSync(path.join(root, 'index-plan.json'), JSON.stringify({ modules: plan }));

    const join = startGradleIndex(root, environmentIn(root), engine);

    expect([sent.runs.length, sent.waits]).toEqual([1, 0]);
    join();
    join();
    expect(sent.waits).toBe(1);
    expect(sentRequests()).toEqual([{ id: ':lib', needs: [], ...written }]);
    expect(sentPlans()).toEqual([
      {
        modules: plan.map(({ id, needs }) => ({ id, needs })),
        report: path.join(root, INDEX_REPORT),
      },
    ]);
  });

  it('does nothing for a build that wrote no plan', () => {
    const root = projectWith({ engine: '' });

    startGradleIndex(root, environmentIn(root), engine)();

    expect(sent.runs).toEqual([]);
  });
});

describe('startMavenIndex', () => {
  const moduleIn = (root: string, name: string, extra: Partial<MavenModule> = {}) =>
    mavenModule({
      coordinates: `demo:${name}`,
      basedir: path.join(root, name),
      sourceRoots: [path.join(root, name, 'src/main/java')],
      ...extra,
    });

  it('plans the whole reactor and sends the checked modules with their generated roots', () => {
    const root = projectWith({
      engine: '',
      'app/target/classes/.keep': '',
      'app/target/generated-sources/annotations/.keep': '',
      'app/src/main/java/.keep': '',
      'app/src/main/kotlin/.keep': '',
      'tools/release-pom.xml': '<project/>',
      'app/pom.xml':
        '<project><profiles><profile><modules><module>../extra</module><module/>' +
        '<module>../tools/release-pom.xml</module></modules></profile></profiles></project>',
    });
    const lib = moduleIn(root, 'lib');
    const app = moduleIn(root, 'app', {
      requires: ['demo:lib', 'demo:app', 'org:other'],
      published: true,
      kotlin: {
        sourceRoots: [path.join(root, 'app/src/main/kotlin')],
        testSourceRoots: [],
        jdkToolchain: undefined,
        allOpen: { annotations: [], presets: [] },
      },
    });

    const { awaitBuildIndex } = startMavenIndex(
      { mavenRoot: root, reactor: [lib, app], built: [lib, app], checked: [app] },
      environmentIn(root),
      engine,
    );

    expect([sent.runs.length, sent.waits]).toEqual([1, 0]);
    awaitBuildIndex();
    expect(sent.waits).toBe(1);

    const annotations = path.join(root, 'app/target/generated-sources/annotations');
    expect(sentRequests()).toEqual([
      {
        id: 'app',
        needs: ['lib'],
        published: true,
        sets: [
          {
            role: 'main',
            classes: [path.join(root, 'app/target/classes')],
            sources: [
              path.join(root, 'app/src/main/java'),
              path.join(root, 'app/src/main/kotlin'),
              annotations,
            ],
            generated: [annotations],
          },
          { role: 'test', classes: [], sources: [], generated: [] },
        ],
        resources: [],
      },
    ]);
    expect(sentPlans()).toEqual([
      {
        modules: [
          { id: 'lib', needs: [] },
          { id: 'app', needs: ['lib'] },
          { id: 'profile:extra', needs: ['lib', 'app'] },
          { id: 'profile:tools', needs: ['lib', 'app'] },
        ],
        report: path.join(root, 'target/nitpicker', INDEX_REPORT),
      },
    ]);
  });

  it('sends every source set the build tool answered for, and the sources of the others', () => {
    const root = projectWith({
      engine: '',
      'app/build/classes/java/main/.keep': '',
      'app/src/main/java/.keep': '',
      'app/src/test/java/.keep': '',
      'app/src/jmh/java/.keep': '',
      'app/pom.xml':
        '<project><profiles><profile><modules><module>../extra</module></modules></profile></profiles></project>',
    });
    const at = path.join(root, 'app');
    const { sets } = moduleOf(
      answeredModuleFields(at, { name: 'app', sets: [{ name: 'main' }, { name: 'test' }] }),
    );
    const otherSets = [{ sourceRoots: [path.join(at, 'src/jmh/java')], resourceRoots: [] }];
    const app = moduleIn(root, 'app', {
      answered: {
        sets,
        otherSets,
        writtenFolders: [],
        dependencies: [],
        projectRoot: at,
        buildFolders: [],
      },
    });

    startMavenIndex(
      {
        mavenRoot: root,
        ...{ reactor: [app], built: [app], checked: [app] },
        unread: [
          { coordinates: ':phone', basedir: path.join(root, 'phone'), requires: ['demo:app'] },
        ],
      },
      environmentIn(root),
      engine,
    ).awaitBuildIndex();

    const main = {
      role: 'main',
      classes: [path.join(at, 'build/classes/java/main')],
      sources: [path.join(at, 'src/main/java')],
      generated: [],
    };
    expect(sentRequests()).toEqual([
      {
        id: 'app',
        needs: [],
        published: false,
        sets: [
          main,
          { ...main, role: 'test', classes: [], sources: [path.join(at, 'src/test/java')] },
          { ...main, classes: [], sources: [path.join(at, 'src/jmh/java')] },
        ],
        resources: [],
      },
    ]);
    expect(sentPlans()).toEqual([
      {
        modules: [
          { id: 'app', needs: [] },
          { id: 'phone', needs: ['app'] },
        ],
        report: path.join(root, 'target/nitpicker', INDEX_REPORT),
      },
    ]);
  });
});

describe('settledByIndex', () => {
  const finding = (rule: string, file: string, line: number) => ({
    tool: 'errorprone',
    rule,
    path: file,
    location: { line },
  });

  it('drops only ThreadLocalUsage inside a field the index calls bounded', () => {
    const root = projectWith({ 'A.java': '', 'B.java': '' });
    const report = path.join(root, INDEX_REPORT);
    const bounded = { source: path.join(root, 'A.java'), line: 4 };
    writeFileSync(report, JSON.stringify({ boundedThreadLocals: [bounded] }));
    const kept = [
      finding('ThreadLocalUsage', 'A.java', 9),
      finding('ThreadLocalUsage', 'B.java', 3),
      finding('OtherCheck', 'A.java', 3),
    ];

    const found = [finding('ThreadLocalUsage', 'A.java', 4), ...kept];

    expect(settledByIndex(found, { projectRoot: root, report })).toEqual(kept);
  });

  it('drops a path finding only where every caller passes a fixed name', () => {
    const root = projectWith({ 'A.java': '' });
    const report = path.join(root, INDEX_REPORT);
    writeFileSync(
      report,
      JSON.stringify({ fixedPaths: [{ source: path.join(root, 'A.java'), line: 4 }] }),
    );
    const onPath = (line: number) => ({
      ...finding('PathFromParameter', 'A.java', line),
      tool: 'pmd',
    });
    const kept = [
      onPath(5),
      finding('PathFromParameter', 'A.java', 4),
      finding('ThreadLocalUsage', 'A.java', 4),
    ];

    expect(settledByIndex([onPath(4), ...kept], { projectRoot: root, report })).toEqual(kept);
  });

  it('drops an empty test class that another module extends', () => {
    const root = projectWith({ 'BaseTest.java': '', 'OtherTest.java': '' });
    const report = path.join(root, INDEX_REPORT);
    const base = { source: path.join(root, 'BaseTest.java'), line: 3 };
    writeFileSync(report, JSON.stringify({ sharedTestBases: [base] }));
    const empty = (file: string, line: number) => ({
      ...finding('TestClassWithoutTestCases', file, line),
      tool: 'pmd',
    });
    const kept = [empty('OtherTest.java', 3), finding('OtherCheck', 'BaseTest.java', 3)];

    expect(
      settledByIndex([empty('BaseTest.java', 3), ...kept], { projectRoot: root, report }),
    ).toEqual(kept);
  });

  it('keeps every finding without a report', () => {
    const root = projectWith({ 'A.java': '' });
    const found = [finding('ThreadLocalUsage', 'A.java', 4)];

    expect(
      settledByIndex(found, { projectRoot: root, report: path.join(root, INDEX_REPORT) }),
    ).toEqual(found);
  });
});
