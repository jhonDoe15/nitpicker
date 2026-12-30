import { mkdtemp, rm } from 'node:fs/promises';
import path from 'node:path';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import {
  type EngineFinding,
  parsedFiles,
  fallbackLines,
  readEngineFindings,
  traceArguments,
  traceLines,
  typedFiles,
} from '../../../../../shared/engine/engine-rows.mts';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { type EngineRun, runEngine } from '../../../../../shared/engine/engine-run.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { ENGINE_FINDINGS_FILE } from '../../../../../shared/engine/engine-findings-file.mts';
import {
  QUEUED_CALL_LIMIT_MS,
  sharedTypedServer,
} from '../../../../../shared/engine/typed-server/typed-server.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../../core/tooling/temporary-files.mts';
import { withTypescript7Project } from '../../typecheck/removed-options/typescript7-config.mts';
import type { TypedCoverage } from '../plan/typed-groups.mts';
import { typeCheckArguments } from '../../eslint/carried/type-check-job.mts';
import { withTypedSessions } from './typed-sessions/typed-sessions.mts';
import { typesArguments } from './typed-sessions/waiting-engine.mts';
import { type EnginePass, type EngineRules, engineRulesOf } from './requests/chosen-rules.mts';
import { type EngineCall, engineCall } from './requests/engine-arguments.mts';
import { answersFor, withNarrowedKeys } from './narrowed-keys/narrowed-keys.mts';
import { answeredOutside } from './outside-project/outside-project.mts';
import { refusedByEveryParser, refusedLine } from './refused/refused-files.mts';
import { isOwnRule } from './replay/decorations/replayed-rules.mts';
import { noteMissingCompiler, noteUnansweredFiles } from './unanswered/unanswered-files.mts';
import { type NodeReplay, nodeReplay, writtenReplay } from './replay/node-replay.mts';
import {
  noteFailedEngine,
  noteMissingEngine,
} from '../../../../../shared/engine/notices/notice-scope.mts';
import { engineRequests, importEngineRequests } from './requests/engine-requests.mts';
import { filesOfRules, LINT_COMMAND, LINT_STEP } from './typed-sessions/lint-step.mts';
import { NO_TYPE_AWARE_RULES, typeAwareRulesOf } from './type-aware/type-aware-rules.mts';
import { typeAwareAnswers, withoutTypeAwareRows } from './type-aware/type-aware-answers.mts';

export type EngineLint = {
  readonly environment: Environment;
  readonly coverage: TypedCoverage;
  readonly replay?: NodeReplay | undefined;
  readonly narrowedKeys: readonly EngineFinding[];
  readonly unfilteredKeys: boolean;
  readonly refused: ReadonlyMap<string, string>;
};

/** An engine call on its way. `expected` is what the caller gets if the engine answers for every file of the call. */
export type StartedEngineLint = {
  readonly expected: EngineLint | undefined;
  readonly answer: Promise<EngineLint>;
};

type Answer = { readonly files: readonly string[]; readonly rows: readonly EngineFinding[] };

const NO_COVERAGE: TypedCoverage = { rules: new Set(), files: new Set() };

function callLimitMs(
  { environment, timeoutMs }: EnginePass,
  rules: EngineRules,
): number | undefined {
  const queued = rules.types !== undefined && sharedTypedServer(environment) !== undefined;
  return queued && timeoutMs !== undefined ? Math.max(timeoutMs, QUEUED_CALL_LIMIT_MS) : timeoutMs;
}

/** What has a lint call answer the lint of a check that it carries too. It comes after the call's own arguments. */
async function besideArguments({ takeBeside }: EnginePass): Promise<readonly string[]> {
  const asked = await takeBeside?.();
  return asked === undefined ? [] : ['--beside', ...asked];
}

async function launched(
  pass: EnginePass,
  rules: EngineRules,
  { binary, call }: { readonly binary: string; readonly call: EngineCall },
): Promise<EngineRun> {
  const { types } = rules;
  const beside = await besideArguments(pass);
  const told = [...call.argumentList, ...beside];
  const early = types === undefined ? undefined : await pass.waiting?.lint(told);
  if (early !== undefined) {
    return early;
  }
  const options = { binary, timeoutMs: callLimitMs(pass, rules) };
  const own = [LINT_COMMAND, ...call.argumentList, ...traceArguments(pass.environment)];
  if (types === undefined) {
    return runEngine([...own, ...beside], options);
  }
  const asked = [...rules.typedFiles, ...rules.narrowedFiles, ...rules.typeAware.files];
  return withTypedSessions(
    { environment: pass.environment, fileCount: new Set(asked).size },
    (compilers) =>
      withTypescript7Project(types.project, (project) =>
        runEngine(
          [
            ...own,
            ...typesArguments({ ...types, project }, compilers),
            ...typeCheckArguments(pass.environment),
            ...beside,
          ],
          options,
        ),
      ),
  );
}

function engineLint(pass: EnginePass, rules: EngineRules): StartedEngineLint {
  const { environment } = pass;
  const { unfilteredKeys, narrowedFiles, typeAware } = rules;
  if (rules.ids.length + narrowedFiles.size + typeAware.ids.size === 0) {
    const nothing = { narrowedKeys: [], unfilteredKeys, refused: new Map<string, string>() };
    const answer = { environment, coverage: NO_COVERAGE, ...nothing };
    return { expected: undefined, answer: Promise.resolve(answer) };
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    noteMissingEngine(LINT_STEP);
    const files = filesOfRules(pass.plan, rules.ids);
    return { expected: undefined, answer: unanswered(pass, rules, files) };
  }
  if (rules.lacksCompiler) {
    noteMissingCompiler();
  }
  const call = engineCall(pass, rules);
  return {
    expected: expectedLint(pass, { ...rules, unfilteredKeys: false }, call.files),
    answer: askedEngine(pass, rules, { binary, call }),
  };
}

async function askedEngine(
  pass: EnginePass,
  rules: EngineRules,
  started: { readonly binary: string; readonly call: EngineCall },
): Promise<EngineLint> {
  const { files, out } = started.call;
  const run = await launched(pass, rules, started);
  if (run.status !== 0) {
    noteFailedEngine(LINT_STEP, LINT_COMMAND, run);
    return unanswered(pass, rules, files);
  }
  const rows = readEngineFindings(out);
  const filtered = answersFor(rules.narrowedFiles, rows);
  return engineOutput(pass, filtered ? { ...rules, unfilteredKeys: false } : rules, {
    files,
    rows,
  });
}

function unanswered(
  pass: EnginePass,
  rules: EngineRules,
  files: readonly string[],
): Promise<EngineLint> {
  return engineOutput(pass, { ...rules, typeAware: NO_TYPE_AWARE_RULES }, { files, rows: [] });
}

type Covered = {
  readonly files: readonly string[];
  readonly findings: readonly EngineFinding[];
  readonly covered: readonly string[];
};

function sectionsOf(
  { requests }: EnginePass,
  { ids }: EngineRules,
  { files, findings, covered }: Covered,
) {
  return {
    file: parsedFiles(files, findings),
    ownFile: files,
    rule: ids,
    typedFile: covered,
    typedRule: ids.filter((ruleId) => requests.isTypedOnEngine(ruleId) && !isOwnRule(ruleId)),
  };
}

function expectedLint(pass: EnginePass, rules: EngineRules, files: readonly string[]): EngineLint {
  const covered = files.filter((file) => rules.typedFiles.has(file));
  const sections = sectionsOf(pass, rules, { files, findings: [], covered });
  const typeAware = typeAwareAnswers(pass, rules, []);
  return {
    environment: pass.environment,
    coverage: { rules: new Set(sections.typedRule), files: new Set(covered) },
    replay: nodeReplay({ findings: [], sections, typeAware }, pass.requests.conditionsHold),
    narrowedKeys: [],
    unfilteredKeys: rules.unfilteredKeys,
    refused: new Map(),
  };
}

async function engineOutput(
  pass: EnginePass,
  rules: EngineRules,
  { files, rows }: Answer,
): Promise<EngineLint> {
  const { findings: answers, narrowedKeys } = withNarrowedKeys(rows);
  const typeAware = typeAwareAnswers(pass, rules, answers);
  const findings = withoutTypeAwareRows(answers, rules.typeAware);
  const outside = answeredOutside(pass, findings);
  const refused = await refusedByEveryParser(pass.projectRoot, findings);
  const handedBack = findings.filter(({ file }) => !refused.has(file));
  traceLines(pass.trace, [
    ...fallbackLines(handedBack, outside),
    ...[...refused.keys()].map(refusedLine),
  ]);
  noteUnansweredFiles(findings, { refused, outside, typedFiles: rules.typedFiles });
  const answered = [...typedFiles(files, findings, outside), ...refused.keys()];
  const covered = answered.filter((file) => rules.typedFiles.has(file));
  const replay = path.join(pass.directory, 'replay.jsonl');
  const sections = sectionsOf(pass, rules, { files, findings, covered });
  const answer = { findings, sections, typeAware };
  return {
    environment: { ...pass.environment, [ENGINE_FINDINGS_FILE]: replay },
    coverage: { rules: new Set(sections.typedRule), files: new Set(covered) },
    replay: writtenReplay(replay, answer, pass.requests.conditionsHold),
    narrowedKeys,
    unfilteredKeys: rules.unfilteredKeys,
    refused,
  };
}

type ReplayPass = Omit<EnginePass, 'requests'> & {
  readonly loadRequests?: (() => Promise<unknown>) | undefined;
};

async function startedEngine({
  loadRequests = importEngineRequests,
  ...engine
}: ReplayPass): Promise<StartedEngineLint> {
  const pass = { ...engine, requests: await engineRequests(loadRequests) };
  const hasTypeAwarePass = pass.next === 'oxlint' && findEngine(pass.environment) !== undefined;
  const typeAware = hasTypeAwarePass ? await typeAwareRulesOf(pass) : NO_TYPE_AWARE_RULES;
  return engineLint(pass, engineRulesOf(pass, typeAware));
}

/** The engine's answer for a caller that has nothing to do beside it, such as the fix worker. */
export async function engineReplay(pass: ReplayPass): Promise<EngineLint> {
  const { answer } = await startedEngine(pass);
  return answer;
}

/** Starts the engine and hands the call to `lint`, which may do other work before it waits for the answer. */
export async function withEngineLint<Result>(
  pass: Omit<ReplayPass, 'directory'>,
  lint: (engine: StartedEngineLint) => Promise<Result>,
): Promise<Result> {
  const directory = trackTemporaryPath(
    await mkdtemp(path.join(runTemporaryFolder(), 'nitpicker-engine-lint-')),
  );
  try {
    const engine = await startedEngine({ ...pass, directory, next: 'oxlint' });
    const [linted] = await Promise.allSettled([lint(engine), engine.answer]);
    if (linted.status === 'rejected') {
      throw linted.reason;
    }
    return linted.value;
  } finally {
    await rm(directory, { recursive: true, force: true });
    untrackTemporaryPath(directory);
  }
}
