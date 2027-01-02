import { closeSync, mkdtempSync, openSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type {
  Evidence,
  EvidenceRequest,
} from '../../../../../shared/conventions/convention-types.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { engineEnvironment } from '../../../../../shared/engine/engine-environment.config.mts';
import { readEngineLinesSync } from '../../../../../shared/engine/engine-rows.mts';
import { sharedLaunch } from '../../../../../shared/engine/checks-session/client.mts';
import type { EngineRun } from '../../../../../shared/engine/engine-run.mts';
import {
  noteFailedEngine,
  noteMissingEngine,
} from '../../../../../shared/engine/notices/notice-scope.mts';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { fieldsOf, parseJson, textsOf } from '../../../../../shared/values/readers.mts';

const COMMAND = 'typescript-convention-evidence';
const FILES_WORTH_A_HELPER = 400;
const STEP = {
  step: COMMAND,
  tool: 'conventions',
  label: 'a JavaScript parser',
  unchecked:
    "The search for the project's assertion helpers, blank lines, soft-delete filters and route auth",
};

function evidenceOf(line: string): Evidence {
  return Object.fromEntries(
    Object.entries(fieldsOf(parseJson(line))).map(([name, found]) => [name, textsOf(found)]),
  );
}

function writeRequests(file: string, requests: readonly EvidenceRequest[]): void {
  const descriptor = openSync(file, 'w');
  try {
    for (const request of requests) {
      writeFileSync(descriptor, `${JSON.stringify(request)}\n`);
    }
  } finally {
    closeSync(descriptor);
  }
}

function answersIn(out: string, run: EngineRun): Evidence[] {
  if (run.status !== 0) {
    noteFailedEngine(STEP, COMMAND, run);
    return [];
  }
  return [...readEngineLinesSync(out, evidenceOf)];
}

/** Starts the engine beside the caller's own work once there are enough files for that to pay. */
export function startEngineEvidence(
  requests: readonly EvidenceRequest[],
): () => readonly Evidence[] {
  const environment = engineEnvironment();
  const binary = findEngine(environment);
  if (binary === undefined) {
    noteMissingEngine(STEP);
    return () => [];
  }
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-conventions-'));
  const asked = path.join(folder, 'requests.jsonl');
  const out = path.join(folder, 'evidence.jsonl');
  writeRequests(asked, requests);
  const launch = sharedLaunch(requests.length < FILES_WORTH_A_HELPER ? 'blocking' : 'detached');
  const ended = launch([COMMAND, '--requests', asked, '--out', out], { binary, environment });
  return () => {
    try {
      return answersIn(out, ended());
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  };
}
