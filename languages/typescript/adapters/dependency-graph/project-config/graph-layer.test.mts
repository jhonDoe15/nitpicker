import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';
import { DEPENDENCY_CRUISER_TOOL } from '../../../preset/project-tools/project-config-files.mts';
import { realDirectoryMaker } from '../../test-support/temporary-roots.mts';
import { projectGraphLayer } from './graph-layer.mts';

const temporaryDirectory = realDirectoryMaker(afterAll);

afterEach(() => {
  vi.unstubAllEnvs();
});

function useProjectConfig(projectConfig: Record<string, unknown>): void {
  const file = path.join(temporaryDirectory('nitpicker-graph-layer-'), 'policy.json');
  const settings = { precedence: ['nitpicker', 'project'], projectConfig };
  writeFileSync(file, JSON.stringify({ tools: { [DEPENDENCY_CRUISER_TOOL]: settings } }));
  vi.stubEnv(HEAD_POLICY_ENV, file);
}

describe('the dependency-cruiser layer of a project', () => {
  it('takes only the parts of the config that have the expected shape', () => {
    const allowed = [{ from: {}, to: {} }];
    useProjectConfig({ forbidden: 'all', allowed, allowedSeverity: 'warn', options: [] });

    expect(projectGraphLayer()?.config).toEqual({ allowed, allowedSeverity: 'warn' });
  });

  it('takes the rule objects and options of the config and drops the rest', () => {
    const rule = { name: 'no-cycles' };
    useProjectConfig({ forbidden: [rule, 'x'], required: [rule], allowed: {}, options: { a: 1 } });

    expect(projectGraphLayer()?.config).toEqual({
      forbidden: [rule],
      required: [rule],
      options: { a: 1 },
    });
  });
});
