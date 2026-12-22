import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { DESIGN_RULES } from '../../../../../shared/project-rules/design/design-rules.mts';
import {
  commitBranch,
  createWorkspace,
  gate,
  committedRepository,
  removeWorkspace,
  toolErrors,
} from '../../../../../core/test-support/gate-repository.mts';
import type { GateResult } from '../../../../../core/test-support/gate-repository.mts';
import { BASE_FILES } from './test-support/base-fixtures.mts';
import { SCENARIOS } from './test-support/scenarios.mts';
import { loadLanguages } from '../../../../../core/languages/language-table.mts';

await loadLanguages(['go']);

const goE2eEnabled = process.env['NITPICKER_GO_E2E'] === '1';

function designFindings(result: GateResult) {
  return result
    .findings('new-findings.json')
    .filter(({ rule }) => DESIGN_RULES.includes(rule))
    .map(({ rule, path, classification }) => `${rule} ${path} ${classification}`)
    .sort();
}

describe.skipIf(!goE2eEnabled)('Go preset design rules end to end', () => {
  let workspace: string;
  let repository: string;
  beforeAll(() => {
    workspace = createWorkspace();
    repository = committedRepository(workspace, BASE_FILES);
    for (const { branch, files } of SCENARIOS) {
      commitBranch(repository, branch, files);
    }
  });
  afterAll(() => {
    removeWorkspace(workspace);
  });

  it.each(SCENARIOS)('$title', async ({ branch, expected }) => {
    const result = await gate(repository, branch);
    expect(toolErrors(result)).toEqual([]);
    expect(designFindings(result)).toEqual(expected);
  });
});
