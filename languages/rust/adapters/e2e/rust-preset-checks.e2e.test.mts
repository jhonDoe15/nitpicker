import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import {
  commitBranch,
  createWorkspace,
  gate,
  newFindings,
  removeWorkspace,
  committedRepository,
  toolErrors,
} from '../../../../core/test-support/gate-repository.mts';
import {
  CRATE_FILES,
  FAILING_PRICE,
  MANIFEST_WITH_RISKY_DEPENDENCIES,
  UNTESTED_ROUNDING,
  WEAKLY_TESTED_AGE,
} from './test-support/rust-fixtures.mts';
import { loadLanguages } from '../../../../core/languages/language-table.mts';

await loadLanguages(['rust']);

const rustE2eEnabled = process.env['NITPICKER_RUST_E2E'] === '1';
const NEW_CHECKS = /^(?:tests|coverage|crap|mutation|cargo-deny|dependencies)\//u;

describe.skipIf(!rustE2eEnabled)('Rust preset tests, coverage, mutation and dependencies', () => {
  let workspace: string;
  let crate: string;

  beforeAll(() => {
    workspace = createWorkspace();
    crate = committedRepository(workspace, CRATE_FILES);
    commitBranch(crate, 'failing', { 'src/price.rs': FAILING_PRICE });
    commitBranch(crate, 'uncovered', {
      'src/lib.rs': 'pub mod price;\npub mod rounding;\n',
      'src/rounding.rs': UNTESTED_ROUNDING,
    });
    commitBranch(crate, 'weak', {
      'src/lib.rs': 'pub mod age;\npub mod price;\n',
      'src/age.rs': WEAKLY_TESTED_AGE,
    });
    commitBranch(crate, 'dependencies', { 'Cargo.toml': MANIFEST_WITH_RISKY_DEPENDENCIES });
  });

  afterAll(() => {
    removeWorkspace(workspace);
  });

  it('fails a change whose test fails', async () => {
    const result = await gate(crate, 'failing');

    expect(await result.exitCode).toBe(1);
    expect(toolErrors(result)).toEqual(['tests/tests-failed .']);
  });

  it('fails a change with code no test runs, and its mutants', async () => {
    const result = await gate(crate, 'uncovered');

    expect(await result.exitCode).toBe(1);
    expect(toolErrors(result)).toEqual([]);
    expect(new Set(newFindings(result).filter((finding) => NEW_CHECKS.test(finding)))).toEqual(
      new Set([
        'coverage/changed-branch-coverage src/rounding.rs',
        'mutation/mutant-survived src/rounding.rs',
      ]),
    );
  });

  it('fails a change whose test lets a mutant survive', async () => {
    const result = await gate(crate, 'weak');

    expect(await result.exitCode).toBe(1);
    expect(toolErrors(result)).toEqual([]);
    expect(newFindings(result).filter((finding) => NEW_CHECKS.test(finding))).toEqual([
      'mutation/mutant-survived src/age.rs',
    ]);
  });

  it('fails a new vulnerable dependency, a new unused one and a new git source', async () => {
    const result = await gate(crate, 'dependencies');

    expect(await result.exitCode).toBe(1);
    expect(toolErrors(result)).toEqual([]);
    expect(newFindings(result).filter((finding) => NEW_CHECKS.test(finding))).toEqual([
      'cargo-deny/source-not-allowed Cargo.toml',
      'cargo-deny/vulnerability Cargo.toml',
      'dependencies/unused-dependency Cargo.toml',
      'dependencies/unused-dependency Cargo.toml',
    ]);
  });
});
