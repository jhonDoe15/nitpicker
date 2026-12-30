import { mkdtempSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../processes/run-folder/run-folder.mts';
import type { EngineHooks } from '../engine-run.mts';
import { fieldOf, listOf } from '../../values/readers.mts';
import { removeQuietly } from '../../values/cleanup/remove-quietly.mts';
import { type EngineFactsRequest, notedFacts } from './engine-facts.mts';

const CALL_STEP = {
  step: 'call-sites',
  tool: 'structure',
  label: 'another check',
  unchecked:
    'The unused-result, needless-parameter, repeated-caller-step and unread-result-field rules',
};

export type CallFactsRequest = EngineFactsRequest & {
  readonly tests: readonly string[];
  readonly entries: readonly string[];
  readonly packages: readonly object[];
  readonly callers: readonly string[];
};

export type CallRows = {
  readonly unused: readonly unknown[];
  readonly needless: readonly unknown[];
  readonly steps: readonly unknown[];
  readonly unread: readonly unknown[];
};

export function callRows(
  { tests, entries, packages, callers, ...request }: CallFactsRequest,
  hooks: EngineHooks = {},
): CallRows {
  if (request.files.length === 0) {
    return { unused: [], needless: [], steps: [], unread: [] };
  }
  const work = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-call-facts-'));
  try {
    const command: [string, ...string[]] = ['call-sites', '--rules-only'];
    for (const [flag, text] of [
      ['--tests', tests.join('\n')],
      ['--entries', entries.join('\n')],
      ['--callers', callers.join('\n')],
      ['--packages', JSON.stringify(packages)],
    ] as const) {
      const listed = path.join(work, flag.slice(2));
      writeFileSync(listed, text);
      command.push(flag, listed);
    }
    const facts = notedFacts({ step: CALL_STEP, command }, request, hooks);
    return {
      unused: listOf(fieldOf(facts, 'unusedResults')),
      needless: listOf(fieldOf(facts, 'needlessParameters')),
      steps: listOf(fieldOf(facts, 'repeatedSteps')),
      unread: listOf(fieldOf(facts, 'unreadFields')),
    };
  } finally {
    removeQuietly(work);
  }
}
