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
  MISTYPED,
  PANICKING_LOOKUP,
  PRINTING_MODULE,
  TESTED_LOOKUP,
  UNFORMATTED,
  UNWRAPPING_MAIN,
  WORKSPACE_FILES,
} from './test-support/rust-fixtures.mts';
import { loadLanguages } from '../../../../core/languages/language-table.mts';

await loadLanguages(['rust']);

const rustE2eEnabled = process.env['NITPICKER_RUST_E2E'] === '1';
const BASE_CHECKS = /^(?:clippy|rustc|rustfmt|build)\//u;

function baseFindings(result: Awaited<ReturnType<typeof gate>>): string[] {
  return newFindings(result).filter((finding) => BASE_CHECKS.test(finding));
}

function memberFindings(result: Awaited<ReturnType<typeof gate>>, member: string): string[] {
  expect(toolErrors(result, member)).toEqual([]);
  return newFindings(result, member).filter((finding) => BASE_CHECKS.test(finding));
}

describe.skipIf(!rustE2eEnabled)('Rust preset end to end', () => {
  let workspace: string;
  let crate: string;
  let members: string;

  beforeAll(() => {
    workspace = createWorkspace();
    crate = committedRepository(workspace, CRATE_FILES);
    commitBranch(crate, 'green', {
      'src/lib.rs': 'pub mod lookup;\npub mod price;\n',
      'src/lookup.rs': TESTED_LOOKUP,
    });
    commitBranch(crate, 'red', {
      'src/lib.rs': 'pub mod doubled;\npub mod lookup;\npub mod price;\n',
      'src/lookup.rs': PANICKING_LOOKUP,
      'src/doubled.rs': UNFORMATTED,
    });
    commitBranch(crate, 'broken', {
      'src/lib.rs': 'pub mod label;\npub mod price;\n',
      'src/label.rs': MISTYPED,
    });
    members = committedRepository(workspace, WORKSPACE_FILES);
    commitBranch(members, 'printing', {
      'crates/core/src/lib.rs': `${WORKSPACE_FILES['crates/core/src/lib.rs'] ?? ''}pub mod greet;\n`,
      'crates/core/src/greet.rs': PRINTING_MODULE,
      'crates/cli/src/main.rs': UNWRAPPING_MAIN,
      'src/lib.rs': PANICKING_LOOKUP,
    });
  });

  afterAll(() => {
    removeWorkspace(workspace);
  });

  it('passes a change whose only unwrap is in a test', async () => {
    const result = await gate(crate, 'green');

    expect(await result.exitCode).toBe(0);
    expect(toolErrors(result)).toEqual([]);
    expect(newFindings(result)).toEqual([]);
  });

  it('fails a change with an unwrap outside tests and an unformatted file', async () => {
    const result = await gate(crate, 'red');

    expect(await result.exitCode).toBe(1);
    expect(toolErrors(result)).toEqual([]);
    expect(baseFindings(result)).toEqual([
      'clippy/unwrap_used src/lookup.rs',
      'rustfmt/format src/doubled.rs',
    ]);
  });

  it('reports a compile error at its line', async () => {
    const result = await gate(crate, 'broken');

    expect(await result.exitCode).toBe(1);
    expect(baseFindings(result)).toEqual(['build/compile-error src/label.rs']);
  });

  it("reports a workspace member's finding under that member, past a lint it denies", async () => {
    const result = await gate(members, 'printing', process.env);

    expect(await result.exitCode).toBe(1);
    expect(memberFindings(result, 'crates/core')).toEqual([
      'clippy/print_stdout src/greet.rs',
      'clippy/unwrap_used src/greet.rs',
    ]);
    expect(memberFindings(result, 'crates/cli')).toEqual(['clippy/unwrap_used src/main.rs']);
    expect(memberFindings(result, '_root')).toEqual(['clippy/unwrap_used src/lib.rs']);
  });
});
