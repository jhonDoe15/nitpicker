import { existsSync } from 'node:fs';
import path from 'node:path';
import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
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
  FEATURE_CHANGE,
  PANICKING_LOOKUP,
  SOURCE_ONLY_CRATE_FILES,
  TESTED_LOOKUP,
  WIDE_FEES,
} from './test-support/rust-fixtures.mts';
import { loadLanguages } from '../../../../core/languages/language-table.mts';
import { fieldOf, listOf, textOf } from '../../../../shared/values/readers.mts';

await loadLanguages(['rust']);

const rustE2eEnabled = process.env['NITPICKER_RUST_E2E'] === '1';
const PATH_WITHOUT_CARGO = (process.env['PATH'] ?? '')
  .split(path.delimiter)
  .filter((folder) => !existsSync(path.join(folder, 'cargo')))
  .join(path.delimiter);
const CARGO_CHECKS = /^(?:clippy|rustc|rustfmt|build)\//u;
const FILE_LIMITS = /^structure\//u;
const BOUNDARIES = /^coupling\//u;
const SKIPPED = '/build-skipped: ';
const SKIPPED_PARTS = ['mutation', 'rust', 'rust-dependencies', 'rust-tests'];
const WIDE_CHANGE = {
  'src/lib.rs': 'pub mod fees;\npub mod lookup;\npub mod price;\n',
  'src/lookup.rs': PANICKING_LOOKUP,
  'src/fees.rs': WIDE_FEES,
};
const GREEN_CHANGE = {
  'src/lib.rs': 'pub mod lookup;\npub mod price;\n',
  'src/lookup.rs': TESTED_LOOKUP,
};

function skippedParts(result: Awaited<ReturnType<typeof gate>>): string[] {
  return listOf(fieldOf(result.json('summary.json'), 'notices'))
    .map(textOf)
    .filter((notice) => notice.includes(SKIPPED))
    .map((notice) => notice.slice(0, notice.indexOf(SKIPPED)))
    .toSorted();
}

function matching(result: Awaited<ReturnType<typeof gate>>, checks: RegExp): string[] {
  return newFindings(result).filter((finding) => checks.test(finding));
}

describe.skipIf(!rustE2eEnabled)('Rust preset source-only runs', () => {
  let workspace: string;
  let sourceOnly: string;
  let full: string;

  beforeAll(() => {
    workspace = createWorkspace();
    sourceOnly = committedRepository(workspace, SOURCE_ONLY_CRATE_FILES);
    commitBranch(sourceOnly, 'wide', WIDE_CHANGE);
    commitBranch(sourceOnly, 'green', GREEN_CHANGE);
    commitBranch(sourceOnly, 'features', FEATURE_CHANGE);
    full = committedRepository(workspace, CRATE_FILES);
    commitBranch(full, 'wide', WIDE_CHANGE);
  });

  afterEach(() => {
    vi.unstubAllEnvs();
  });

  afterAll(() => {
    removeWorkspace(workspace);
  });

  it('checks the files without cargo on the PATH and names the steps it skipped', async () => {
    vi.stubEnv('PATH', PATH_WITHOUT_CARGO);

    const result = await gate(sourceOnly, 'wide');

    expect(await result.exitCode).toBe(1);
    expect(toolErrors(result)).toEqual([]);
    expect(matching(result, CARGO_CHECKS)).toEqual([]);
    expect(matching(result, FILE_LIMITS)).toEqual(['structure/line-length-limit src/fees.rs']);
    expect(skippedParts(result)).toEqual(SKIPPED_PARTS);
  });

  it('passes a clean change without cargo on the PATH', async () => {
    vi.stubEnv('PATH', PATH_WITHOUT_CARGO);

    const result = await gate(sourceOnly, 'green');

    expect(await result.exitCode).toBe(0);
    expect(toolErrors(result)).toEqual([]);
    expect(newFindings(result)).toEqual([]);
    expect(skippedParts(result)).toEqual(SKIPPED_PARTS);
  });

  it('reports the feature boundaries a change breaks, without cargo', async () => {
    vi.stubEnv('PATH', PATH_WITHOUT_CARGO);

    const result = await gate(sourceOnly, 'features');

    expect(toolErrors(result)).toEqual([]);
    expect(matching(result, BOUNDARIES).toSorted()).toEqual([
      'coupling/feature-cycle src/features/billing/rates.rs',
      'coupling/feature-cycle src/features/orders/mod.rs',
      'coupling/feature-internal-import src/features/orders/mod.rs',
      'coupling/shared-imports-feature src/shared/money.rs',
    ]);
  });

  it('runs the cargo steps too on the same change with cargo and no "build" in "disable"', async () => {
    const result = await gate(full, 'wide');

    expect(await result.exitCode).toBe(1);
    expect(toolErrors(result)).toEqual([]);
    expect(matching(result, CARGO_CHECKS)).toEqual([
      'clippy/unwrap_used src/lookup.rs',
      'rustfmt/format src/fees.rs',
    ]);
    expect(matching(result, FILE_LIMITS)).toEqual(['structure/line-length-limit src/fees.rs']);
    expect(skippedParts(result)).toEqual([]);
  });
});
