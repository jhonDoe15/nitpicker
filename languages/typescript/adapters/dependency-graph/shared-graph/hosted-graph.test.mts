import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { PACKAGE_ROOT } from '../../../../../core/tooling/tool-resolution.mts';
import type { RunHostRequest } from '../../../../../shared/processes/run-hosts/run-host-client.mts';
import { fieldOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import { readLayout } from '../../../preset/head-policy.mts';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';
import { writeFileTree } from '../../test-support/file-tree.mts';
import { realDirectoryMaker } from '../../test-support/temporary-roots.mts';
import { loadDependencyGraph } from '../project-dependency-graph.mts';
import { graphFileBeside } from '../engine-graph/graph-checks.mts';
import { loadProjectModules, withoutExcludedModules } from './project-modules.mts';

const temporaryDirectory = realDirectoryMaker(afterAll);

afterEach(() => {
  vi.unstubAllEnvs();
});

function request() {
  const projectRoot = temporaryDirectory('nitpicker-hosted-graph-');
  writeFileTree(projectRoot, { 'package.json': '{"name":"p"}\n' });
  return { projectRoot, policyRoot: PACKAGE_ROOT, liveProjectRoot: PACKAGE_ROOT, patterns: ['.'] };
}

function answering(graph: string, asked: unknown[] = []) {
  return (host: RunHostRequest) => {
    const entry = parseJson(readFileSync(textOf(host.args[0]), 'utf8'));
    asked.push(entry);
    writeFileSync(graphFileBeside(textOf(fieldOf(entry, 'checks'))), graph);
    return Promise.resolve({ status: 0, signal: undefined, stdout: '{}', stderr: '' });
  };
}

describe('a graph answered by a host', () => {
  it('reads a graph that is not an object as an empty report', async () => {
    const graph = await loadDependencyGraph({ ...request(), exclude: undefined }, answering('1'));

    expect(graph).toEqual({});
  });

  it('does not repeat the layout exclusion that the request already holds', async () => {
    const policy = path.join(temporaryDirectory('nitpicker-hosted-policy-'), 'policy.json');
    writeFileTree(path.dirname(policy), {
      'policy.json': JSON.stringify({ exclude: ['generated/**'] }),
    });
    vi.stubEnv(HEAD_POLICY_ENV, policy);
    const layout = textOf(readLayout().excludePattern);
    const asked: unknown[] = [];

    await loadDependencyGraph({ ...request(), exclude: `^old|${layout}` }, answering('{}', asked));

    expect(asked.map((entry) => fieldOf(entry, 'exclude'))).toEqual([`^old|${layout}`]);
  });

  it('refuses a report without a modules array', async () => {
    await expect(loadProjectModules(request(), answering('{}'))).rejects.toThrow(
      new TypeError('dependency-cruiser report is missing its modules array'),
    );
  });

  it('keeps a module that lists no dependencies as it is', () => {
    expect(withoutExcludedModules({ modules: [{ source: 'src/a.ts' }] })).toEqual({
      modules: [{ source: 'src/a.ts' }],
    });
  });
});
