import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { TransientBuildError } from '../../../../../core/tooling/build-once/build-once.mts';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import { startRunHosts } from '../../../../../core/projects/run/execution/run-hosts/run-hosts.mts';
import {
  RUN_ALONE_STATUS,
  RUN_HOSTS_VARIABLE,
  type RunHostAnswer,
  type RunHostRequest,
  runOnRunHost,
} from '../../../../../shared/processes/run-hosts/run-host-client.mts';
import { fieldOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import { resolveHeadPolicy } from '../../../preset/head-policy.mts';
import { writeFileTree } from '../../test-support/file-tree.mts';
import { realDirectoryMaker } from '../../test-support/temporary-roots.mts';
import { type CruiseReport, loadDependencyGraph } from '../project-dependency-graph.mts';
import { builtGraphText } from './graph-build.mts';
import { hostedRun } from '../graph-entry/graph-entry.mts';
import { loadTree } from '../../../../../shared/project-files/repository-listing.mts';
import { seededTree } from '../../../../../shared/project-files/seeded/seeded-trees.mts';

const temporaryDirectory = realDirectoryMaker(afterAll);

afterEach(() => {
  vi.unstubAllEnvs();
});

function project(): string {
  const root = temporaryDirectory('nitpicker-graph-build-');
  writeFileTree(root, {
    'package.json': '{"name":"p","type":"module"}\n',
    'lib/a.ts':
      "import { b } from './b';\nimport { fixture } from '../spec/fixture';\nexport const a = b + fixture;\n",
    'lib/b.ts': 'export const b = 1;\n',
    'src/c.ts': 'export const c = 1;\n',
    'spec/fixture.ts': 'export const fixture = 1;\n',
  });
  return root;
}

function policyFile(policy: unknown): string {
  const file = path.join(temporaryDirectory('nitpicker-graph-policy-'), 'policy.json');
  writeFileSync(file, `${JSON.stringify(policy)}\n`);
  return file;
}

const DEFAULT_POLICY = policyFile(resolveHeadPolicy({}));
const LIB_POLICY = policyFile(
  resolveHeadPolicy({ layout: { sourceRoots: ['lib'], testRoots: ['spec'] } }),
);

function graphOf(root: string, host?: typeof runOnRunHost): Promise<CruiseReport> {
  return loadDependencyGraph(
    {
      projectRoot: root,
      policyRoot: PACKAGE_ROOT,
      liveProjectRoot: PACKAGE_ROOT,
      patterns: ['lib', 'spec'],
      exclude: undefined,
    },
    host,
  );
}

function comparable(graph: CruiseReport): unknown {
  return { modules: graph.modules, violations: graph.summary?.violations };
}

function ruleNames(graph: CruiseReport): string[] {
  return listOf(graph.summary?.violations)
    .map((violation) => textOf(fieldOf(fieldOf(violation, 'rule'), 'name')))
    .sort();
}

function isProductionToTest(name: string): boolean {
  return name === 'no-production-to-test';
}

function recording(answers: (RunHostAnswer | undefined)[]): typeof runOnRunHost {
  return async (request) => {
    const answer = await runOnRunHost(request);
    answers.push(answer);
    return answer;
  };
}

function answering(answer: RunHostAnswer | undefined, requests: RunHostRequest[] = []) {
  return (request: RunHostRequest) => {
    requests.push(request);
    return Promise.resolve(answer);
  };
}

const GRAPH_REQUEST = {
  cruiser: path.join(PACKAGE_ROOT, 'node_modules/dependency-cruiser'),
  patterns: ['lib', 'spec'],
  config: path.join(PACKAGE_ROOT, 'missing.config.mjs'),
};

describe('building a graph of a project without code that the policy config includes', () => {
  it('fails as the compiler does', async () => {
    const root = temporaryDirectory('nitpicker-graph-build-');
    writeFileTree(root, {
      'package.json': '{"name":"p"}\n',
      'lib/a.css': 'a {}\n',
      'spec/a.css': 'a {}\n',
    });
    vi.stubEnv('NITPICKER_POLICY', LIB_POLICY);

    await expect(graphOf(root)).rejects.toThrow('error TS18003: No inputs were found');
  });
});

describe('building a graph on the run hosts', () => {
  describe('with each policy of a package', () => {
    let hosts: Awaited<ReturnType<typeof startRunHosts>>;

    beforeAll(async () => {
      hosts = await startRunHosts({});
    });

    afterAll(async () => {
      await hosts.close();
    });

    async function builtAloneAndHosted(policy: string, answers: (RunHostAnswer | undefined)[]) {
      const root = project();
      vi.stubEnv('NITPICKER_POLICY', policy);
      const alone = await graphOf(root);
      vi.stubEnv(RUN_HOSTS_VARIABLE, textOf(hosts.environment[RUN_HOSTS_VARIABLE]));
      const hosted = await graphOf(root, recording(answers));
      return { alone, hosted };
    }

    it('builds the default policy on one host as its own child would', async () => {
      const answers: (RunHostAnswer | undefined)[] = [];

      const { alone, hosted } = await builtAloneAndHosted(DEFAULT_POLICY, answers);

      expect(answers.map((answer) => answer?.status)).toEqual([0]);
      expect(comparable(hosted)).toEqual(comparable(alone));
      expect(ruleNames(hosted).filter(isProductionToTest)).toEqual([]);
    });

    it('builds a package with its own source and test roots on one host as its own child would', async () => {
      const answers: (RunHostAnswer | undefined)[] = [];

      const { alone, hosted } = await builtAloneAndHosted(LIB_POLICY, answers);

      expect(answers.map((answer) => answer?.status)).toEqual([0]);
      expect(comparable(hosted)).toEqual(comparable(alone));
      expect(ruleNames(hosted).filter(isProductionToTest)).toEqual(['no-production-to-test']);
      expect(listOf(hosted.modules)).toHaveLength(3);
    });
  });

  it('asks the host with the request file and the package folder', async () => {
    const root = project();
    const requests: RunHostRequest[] = [];
    const graph = '{"modules":[],"summary":{}}';
    const text = await builtGraphText(
      { ...GRAPH_REQUEST, projectRoot: root },
      answering({ status: 0, signal: undefined, stdout: graph, stderr: '' }, requests),
    );

    expect(text).toBe(graph);
    expect(requests.map(({ cwd, args }) => [cwd, args.length])).toEqual([[root, 1]]);
    expect(path.basename(textOf(requests[0]?.script))).toMatch(/^graph-entry\.m[jt]s$/u);
  });

  it.each([
    ['the run has no hosts', undefined],
    ['the host asks to run alone', { status: RUN_ALONE_STATUS, signal: undefined }],
    ['the host died', { status: undefined, signal: 'SIGKILL' as const }],
  ])('builds the graph in its own child when %s', async (_reason, ending) => {
    const root = project();
    const answer = ending === undefined ? undefined : { ...ending, stdout: '', stderr: '' };

    await expect(
      builtGraphText({ ...GRAPH_REQUEST, projectRoot: root }, answering(answer)),
    ).rejects.toThrow(/^dependency-cruiser exited with 1: .*missing\.config\.mjs/su);
  });

  it('gives a transient failure when the host gave no answer in time', async () => {
    const root = project();
    const answer = { status: undefined, signal: undefined, stdout: '', stderr: 'no answer' };

    await expect(
      builtGraphText({ ...GRAPH_REQUEST, projectRoot: root }, answering(answer)),
    ).rejects.toBeInstanceOf(TransientBuildError);
  });

  it('reports a failed hosted build with its diagnostic', async () => {
    const root = project();
    const answer = { status: 1, signal: undefined, stdout: '', stderr: 'ERROR: broken' };

    await expect(
      builtGraphText({ ...GRAPH_REQUEST, projectRoot: root }, answering(answer)),
    ).rejects.toThrow(/^dependency-cruiser exited with 1: .*broken/su);
  });

  it('leaves no seeded tree behind in the host once a build ends', async () => {
    const folder = temporaryDirectory('nitpicker-graph-seed-');
    const requestFile = path.join(folder, 'request.json');
    const treeSeed = path.join(folder, 'tree.jsonl');
    writeFileSync(requestFile, JSON.stringify({ ...GRAPH_REQUEST, cruiser: folder, treeSeed }));
    const written: string[] = [];
    const sink = { write: (text: string) => written.push(text) };

    expect(await hostedRun([requestFile], { stdout: sink, stderr: sink })).toBe(1);
    expect(seededTree(folder, loadTree)).toBeUndefined();
  });

  it('passes on the failure of a graph child that cannot start', async () => {
    const missing = path.join(temporaryDirectory('nitpicker-graph-missing-'), 'no-such-package');

    await expect(
      builtGraphText({ ...GRAPH_REQUEST, projectRoot: missing }, answering(undefined)),
    ).rejects.toThrow(/ENOENT/u);
  });

  it('gives a transient failure when the graph child is killed', async () => {
    const root = project();
    const killer = path.join(temporaryDirectory('nitpicker-graph-killer-'), 'kill.cjs');
    writeFileSync(killer, "process.kill(process.pid, 'SIGKILL');\n");
    vi.stubEnv('NODE_OPTIONS', `--require ${killer}`);

    await expect(
      builtGraphText({ ...GRAPH_REQUEST, projectRoot: root }, answering(undefined)),
    ).rejects.toBeInstanceOf(TransientBuildError);
  });
});
