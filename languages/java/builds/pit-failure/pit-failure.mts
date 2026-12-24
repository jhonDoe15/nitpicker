import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { textOf } from '../../../../shared/values/readers.mts';
import type { JavaFinding } from '../../adapters/typed/java-values.mts';
import { MUTATION_FAILED_PART_RULE } from '../../../../shared/rules/finding-parts.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  withTroubleshooting,
} from '../../../../shared/messages/troubleshooting.mts';
import { leadWithUnmutatedSummary, pitPartFiles } from './pit-skipped.mts';

const PIT_FAILURE_FILE = 'failure.txt';

export function writePitFailure(pitDir: string, error: unknown): void {
  writeFileSync(
    path.join(pitDir, PIT_FAILURE_FILE),
    error instanceof Error ? error.message : String(error),
  );
}

export function pitFailureFindings(reportRoot: string, moduleDir = ''): JavaFinding[] {
  const pitRoot = path.join(reportRoot, 'pit');
  return pitPartFiles(pitRoot, PIT_FAILURE_FILE).map(({ part, file }) => ({
    tool: 'pit',
    rule: MUTATION_FAILED_PART_RULE,
    path: '.',
    identity: [MUTATION_FAILED_PART_RULE, moduleDir || '.', part].filter(Boolean).join(':'),
    symbol: moduleDir || '.',
    message: textOf(
      withTroubleshooting(
        leadWithUnmutatedSummary(pitRoot, part, readFileSync(file, 'utf8').trim()),
        TROUBLESHOOTING_ANCHORS.pitFails,
      ),
    ),
    classification: 'tool-error',
  }));
}

type PitBudget = {
  readonly commandTimeoutMs?: number | undefined;
  readonly pitDeadlineMs?: number | undefined;
};

export function gradlePitDeadlineMs(
  { commandTimeoutMs, pitDeadlineMs }: PitBudget,
  reserveMs: number,
  now = Date.now(),
): number {
  const timeoutMs = commandTimeoutMs ?? Number.POSITIVE_INFINITY;
  return Math.min(now + timeoutMs - reserveMs, pitDeadlineMs ?? Number.POSITIVE_INFINITY);
}
