import path from 'node:path';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { readRustSources } from '../../../structure/rust-sources.mts';
import type { RustPolicy } from '../../../rust-types.mts';
import { rustRuleFindings } from '../../engine-rules.mts';

const CYCLE_RULES = ['package-cycle', 'feature-cycle'];

const tree = scratchTrees('nitpicker-rust-cycles-');

export const engine = findEngine({});

function manifestsOf(files: Readonly<Record<string, string>>): Record<string, string> {
  const crates = new Set(
    Object.keys(files).map((file) => /^(?<crate>crates\/[^/]+)\//u.exec(file)?.groups?.['crate']),
  );
  return Object.fromEntries(
    [...crates].map((crate) => [
      crate === undefined ? 'Cargo.toml' : `${crate}/Cargo.toml`,
      `[package]\nname = "${crate?.replace('/', '-') ?? 'shop'}"\nversion = "0.1.0"\nedition = "2024"\n`,
    ]),
  );
}

export function cycleFindings(files: Readonly<Record<string, string>>, policy: RustPolicy = {}) {
  const root = tree({ ...manifestsOf(files), ...files });
  return rustRuleFindings(
    {
      projectRoot: root,
      liveRoot: root,
      environment: { NITPICKER_ENGINE: engine ?? '' },
      timeoutMs: 60_000,
      targetDirectory: path.join(root, 'target'),
      snapshot: 'head',
    },
    readRustSources(root),
    { policy },
  ).filter(({ rule }) => CYCLE_RULES.includes(rule));
}

export function cycles(files: Readonly<Record<string, string>>, policy: RustPolicy = {}): string[] {
  return cycleFindings(files, policy).map(
    ({ rule, path: file, identity }) => `${rule} ${file} ${identity}`,
  );
}
