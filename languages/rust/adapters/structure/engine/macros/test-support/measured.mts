import path from 'node:path';
import { findEngine } from '../../../../../../../shared/engine/engine-binary.mts';
import { scratchTrees } from '../../../../../../../shared/test-support/scratch-trees.mts';
import { readRustSources } from '../../../rust-sources.mts';
import { engineFunctions, rustFunctionFindings } from '../../engine-findings.mts';

const tree = scratchTrees('nitpicker-rust-select-');

export const engine = findEngine({});

function functionsOf(code: string) {
  const root = tree({ 'src/lib.rs': code });
  const context = {
    projectRoot: root,
    liveRoot: root,
    environment: { NITPICKER_ENGINE: engine ?? '' },
    timeoutMs: 60_000,
    targetDirectory: path.join(root, 'target'),
    snapshot: 'head',
  } as const;
  return { context, functions: engineFunctions(context, readRustSources(root)) ?? [] };
}

type Measured = {
  readonly name: string;
  readonly statements: number;
  readonly nesting: number;
  readonly complexity: number;
};

export function measured(code: string): Measured[] {
  return functionsOf(code).functions.map(({ name, statements, maxControlNesting, complexity }) => ({
    name,
    statements,
    nesting: maxControlNesting,
    complexity,
  }));
}

export function limitFindings(code: string): string[] {
  const { context, functions } = functionsOf(code);
  return rustFunctionFindings(context, functions).map(
    ({ rule, location }) => `${rule} ${String(location?.line)}`,
  );
}
