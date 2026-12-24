import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { parseJson } from '../../../../shared/values/readers.mts';
import { indexGradleBuild } from './gradle-index.mts';
import { indexMavenBuild } from './maven-index.mts';
import { indexBuild } from './index-run.mts';

const sent = vi.hoisted(() => ({
  runs: [] as { requests: string[]; plan: string }[],
  status: 0,
}));

vi.mock(import('../../../../shared/engine/engine-run.mts'), async (original) => ({
  ...(await original()),
  runEngineSync: (argumentList: readonly string[]) => {
    const inbox = argumentList.at(-1) ?? '';
    const names = readdirSync(inbox).sort();
    sent.runs.push({
      requests: names
        .filter((name) => name.endsWith('.index-module.json'))
        .map((name) => readFileSync(path.join(inbox, name), 'utf8')),
      plan: readFileSync(path.join(inbox, 'finish'), 'utf8'),
    });
    return { status: sent.status, stdout: '', stderr: 'broken' };
  },
}));

const projectWith = useTempProjects('nitpicker-build-index-');

function environmentIn(root: string): Record<string, string> {
  return { NITPICKER_ENGINE: path.join(root, 'engine') };
}

const sentRequests = (): unknown[] => sent.runs.flatMap((run) => run.requests.map(parseJson));
const sentPlans = (): unknown[] => sent.runs.map((run) => parseJson(run.plan));

beforeEach(() => {
  sent.runs.length = 0;
  sent.status = 0;
});

describe('indexBuild', () => {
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

    indexBuild({ planned, modules: [module(root)], report }, environmentIn(root));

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
    const root = projectWith({ engine: '', 'build-index.json': '{}' });
    const report = path.join(root, 'build-index.json');

    indexBuild(
      { planned: [], modules: [module(root)], report },
      { ...environmentIn(root), ...extra },
    );

    expect(sent.runs).toEqual([]);
    expect(existsSync(report)).toBe(false);
  });

  it('warns when the engine does not write the index', () => {
    const root = projectWith({ engine: '' });
    const warning = vi.spyOn(process, 'emitWarning').mockImplementation(() => undefined);
    sent.status = 2;

    indexBuild(
      { planned: [], modules: [module(root)], report: path.join(root, 'r.json') },
      environmentIn(root),
    );

    expect(warning).toHaveBeenCalledWith('the build index was not written: broken');
    warning.mockRestore();
  });
});

describe('indexGradleBuild', () => {
  it('warns instead of failing the run on a plan it cannot read', () => {
    const root = projectWith({ engine: '', 'index-plan.json': 'no json' });
    const warning = vi.spyOn(process, 'emitWarning').mockImplementation(() => undefined);

    indexGradleBuild(root, environmentIn(root));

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

    indexGradleBuild(root, environmentIn(root));

    expect(sentRequests()).toEqual([{ id: ':lib', needs: [], ...written }]);
    expect(sentPlans()).toEqual([
      {
        modules: plan.map(({ id, needs }) => ({ id, needs })),
        report: path.join(root, 'build-index.json'),
      },
    ]);
  });

  it('does nothing for a build that wrote no plan', () => {
    const root = projectWith({ engine: '' });

    indexGradleBuild(root, environmentIn(root));

    expect(sent.runs).toEqual([]);
  });
});

describe('indexMavenBuild', () => {
  const moduleIn = (root: string, name: string, extra: Record<string, unknown> = {}) => ({
    coordinates: `demo:${name}`,
    packaging: 'jar',
    basedir: path.join(root, name),
    buildDirectory: path.join(root, name, 'target'),
    outputDirectory: path.join(root, name, 'target/classes'),
    testOutputDirectory: path.join(root, name, 'target/test-classes'),
    sourceRoots: [path.join(root, name, 'src/main/java')],
    testSourceRoots: [],
    resourceRoots: [],
    requires: [],
    published: false,
    ...extra,
  });

  it('plans the whole reactor and sends the checked modules with their generated roots', () => {
    const root = projectWith({
      engine: '',
      'app/target/classes/.keep': '',
      'app/target/generated-sources/annotations/.keep': '',
      'app/src/main/java/.keep': '',
      'app/src/main/kotlin/.keep': '',
      'app/pom.xml':
        '<project><profiles><profile><modules><module>../extra</module></modules></profile>' +
        '</profiles></project>',
    });
    const lib = moduleIn(root, 'lib');
    const app = moduleIn(root, 'app', {
      requires: ['demo:lib', 'demo:app', 'org:other'],
      published: true,
      kotlin: { sourceRoots: [path.join(root, 'app/src/main/kotlin')], testSourceRoots: [] },
    });

    indexMavenBuild(
      { mavenRoot: root, reactor: [lib, app], built: [lib, app], checked: [app] },
      environmentIn(root),
    );

    const annotations = path.join(root, 'app/target/generated-sources/annotations');
    expect(sentRequests()).toEqual([
      expect.objectContaining({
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
      }),
    ]);
    expect(sentPlans()).toEqual([
      {
        modules: [
          { id: 'lib', needs: [] },
          { id: 'app', needs: ['lib'] },
          { id: 'profile:extra', needs: ['lib', 'app'] },
        ],
        report: path.join(root, 'target/nitpicker/build-index.json'),
      },
    ]);
  });
});
