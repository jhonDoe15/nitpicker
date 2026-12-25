import path from 'node:path';
import { findEngine } from '../../../../../../../shared/engine/engine-binary.mts';
import { scratchTrees } from '../../../../../../../shared/test-support/scratch-trees.mts';
import type { FindingRow } from '../../../../rust-types.mts';
import { readRustSources } from '../../../rust-sources.mts';
import { engineFunctions, rustUnitFindings } from '../../engine-findings.mts';

const tree = scratchTrees('nitpicker-rust-copies-');
const PAIR = /^(?<name>.+?) is a copy of (?<other>.+?) \((?<place>[^)]+)\)/u;

export const engine = findEngine({});

export function copyFindings(files: Readonly<Record<string, string>>): FindingRow[] {
  const root = tree(files);
  const context = {
    projectRoot: root,
    liveRoot: root,
    environment: { NITPICKER_ENGINE: engine ?? '' },
    timeoutMs: 60_000,
    targetDirectory: path.join(root, 'target'),
    snapshot: 'head',
  } as const;
  const sources = readRustSources(root);
  return rustUnitFindings(context, sources, {
    policy: {},
    functions: engineFunctions(context, sources) ?? [],
  }).filter(({ rule }) => rule === 'near-duplicate');
}

export function copiedPairs(files: Readonly<Record<string, string>>): string[] {
  return copyFindings(files).map(({ path: file, message }) => {
    const found = PAIR.exec(message)?.groups;
    return `${file} ${String(found?.['name'])} = ${String(found?.['place'])} ${String(found?.['other'])}`;
  });
}
