import { mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../engine/engine-binary.mts';
import { engineEnvironment } from '../../engine/engine-environment.config.mts';
import { readEngineLinesSync } from '../../engine/engine-rows.mts';
import { runEngineSync } from '../../engine/engine-run.mts';
import { writeLines } from '../../filesystem.mts';
import { runTemporaryFolder } from '../../processes/run-folder/run-folder.mts';
import type { NearFinding } from '../../rules/near-duplicates/near-types.mts';
import { present } from '../tree/nodes.mts';
import type { NearUnit } from '../tree/tree-types.mts';
import { javascriptUnits } from './javascript.mts';

type SourceOptions = { readonly file?: string; readonly commutes?: true };

const parseFinding: (text: string) => NearFinding = JSON.parse;

/** Every pair the engine judges a copy among the units, before the rules leave any out. */
export function judgedPairs(units: readonly NearUnit[]): NearFinding[] {
  const binary = present(findEngine(engineEnvironment()));
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-judged-'));
  try {
    const input = path.join(folder, 'units.jsonl');
    const out = path.join(folder, 'out.jsonl');
    const header = { start: 1, end: 1, tokens: 1, final: false, test: false, excepted: false };
    const lines = units.flatMap(({ file, name, tree, ...rest }) => [
      JSON.stringify({ ...header, ...rest, file, name }),
      JSON.stringify(tree),
    ]);
    const options = JSON.stringify({ exactCopiesReported: true, allPairs: true });
    writeLines(input, [options, ...lines], (line) => line);
    const args = ['near-duplicate-report', '--in', input, '--out', out];
    const { status, stderr } = runEngineSync(args, { binary, timeoutMs: 60_000 });
    if (status !== 0) {
      throw new Error(`near-duplicate-report ended with status ${String(status)}: ${stderr}`);
    }
    return [...readEngineLinesSync(out, parseFinding)];
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

export function proveSource(source: string, options?: SourceOptions): NearFinding | undefined {
  return judgedPairs(javascriptUnits(source, options).slice(0, 2))[0];
}

export function provedSource(source: string, options?: SourceOptions): NearFinding {
  return present(proveSource(source, options));
}

export function verdictOf(source: string, options?: SourceOptions): string | undefined {
  return proveSource(source, options)?.verdict;
}
