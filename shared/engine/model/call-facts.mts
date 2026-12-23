import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import type { EngineHooks } from '../engine-run.mts';
import { fieldOf, listOf } from '../../values/readers.mts';
import { removeQuietly } from '../../values/cleanup/remove-quietly.mts';
import { type EngineFactsRequest, engineFacts } from './engine-facts.mts';

export type CallFactsRequest = EngineFactsRequest & {
  readonly tests: readonly string[];
  readonly entries: readonly string[];
  readonly packages: readonly object[];
};

export function unusedResults(
  { tests, entries, packages, ...request }: CallFactsRequest,
  hooks: EngineHooks = {},
): readonly unknown[] {
  if (request.files.length === 0) {
    return [];
  }
  const work = mkdtempSync(path.join(tmpdir(), 'nitpicker-call-facts-'));
  try {
    const command = ['call-sites'];
    for (const [flag, text] of [
      ['--tests', tests.join('\n')],
      ['--entries', entries.join('\n')],
      ['--packages', JSON.stringify(packages)],
    ] as const) {
      const listed = path.join(work, flag.slice(2));
      writeFileSync(listed, text);
      command.push(flag, listed);
    }
    return listOf(fieldOf(engineFacts(command, request, hooks), 'unusedResults'));
  } finally {
    removeQuietly(work);
  }
}
