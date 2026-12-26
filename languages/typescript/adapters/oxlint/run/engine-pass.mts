import { writeFileSync } from 'node:fs';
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
import { runEngineSync } from '../../../../../shared/engine/engine-run.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { ENGINE_FINDINGS_FILE } from '../../../../../shared/engine/engine-findings-file.mts';
import {
  QUEUED_CALL_LIMIT_MS,
  sharedTypedServer,
} from '../../../../../shared/engine/typed-server/typed-server.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../../core/tooling/temporary-files.mts';
import { withTypescript7Config } from '../../typecheck/removed-options/typescript7-config.mts';
import type { PlanGroup } from '../plan/oxlint-shapes.mts';
import type { TypedCoverage } from '../plan/typed-groups.mts';
import { reactSettings } from '../plan/react-version.mts';
import { withTypedSessions } from './typed-sessions/typed-sessions.mts';
import { type EnginePass, type EngineRules, engineRulesOf } from './requests/chosen-rules.mts';
import {
  answersFor,
  NARROWED_KEYS_RULE,
  withNarrowedKeys,
} from './narrowed-keys/narrowed-keys.mts';
import { answeredOutside } from './outside-project/outside-project.mts';
import { refusedByEveryParser, refusedLine } from './refused/refused-files.mts';
import { isOwnRule } from './replay/decorations/replayed-rules.mts';
import { noteMissingCompiler, noteUnansweredFiles } from './unanswered/unanswered-files.mts';
import { type NodeReplay, writtenReplay } from './replay/node-replay.mts';
import {
  noteFailedEngine,
  noteMissingEngine,
} from '../../../../../shared/engine/notices/notice-scope.mts';
import {
  isTestingLibraryRule,
  UTILS_MODULE_SETTING,
} from './testing-library/testing-library-scope.mts';
import { engineRequests, importEngineRequests } from './requests/engine-requests.mts';
import { filesOfRules, LINT_COMMAND, LINT_STEP } from './requests/lint-step.mts';

type EngineLint = {
  readonly environment: Environment;
  readonly coverage: TypedCoverage;
  readonly replay?: NodeReplay | undefined;
  readonly narrowedKeys: readonly EngineFinding[];
  readonly unfilteredKeys: boolean;
  readonly refused: ReadonlyMap<string, string>;
};

const NO_COVERAGE: TypedCoverage = { rules: new Set(), files: new Set() };

function listedLine(
  { projectRoot, environment, requests }: EnginePass,
  { group, file, chosen }: { group: PlanGroup; file: string; chosen: ReadonlySet<string> },
) {
  const filename = path.join(projectRoot, file);
  const project = { root: projectRoot, environment, globals: group.globals ?? {} };
  const value = fieldOf(group.settings, UTILS_MODULE_SETTING);
  const fallback = Object.keys(group.rules).some((id) => chosen.has(id) && isTestingLibraryRule(id))
    ? [`testing-library/fallback-utils-module=${typeof value === 'string' ? value : ''}`]
    : [];
  return [
    filename,
    file,
    ...requests.engineSettings({ rules: group.rules, filename, chosen, project }),
    ...fallback,
    ...reactSettings(group, projectRoot, chosen),
    ...requests.regexpSettings(group, chosen),
    ...requests.vitestSettings(group, chosen),
    ...requests.jestSettings(group, chosen),
    ...requests.formatjsSettings(group, chosen),
    ...requests.browserTestSettings(group, chosen),
  ].join('\t');
}

function engineArguments(
  pass: EnginePass,
  rules: EngineRules,
  compilers: readonly string[],
): { readonly argumentList: string[]; readonly files: string[]; readonly out: string } {
  const { plan, directory } = pass;
  const chosen = new Set(rules.ids);
  const groups = plan.groups.filter(
    (group) =>
      Object.keys(group.rules).some((id) => chosen.has(id)) ||
      group.files.some((file) => rules.narrowedFiles.has(file)),
  );
  const probes = rules.narrowedFiles.size > 0 ? [NARROWED_KEYS_RULE] : [];
  const lines = new Map(
    groups.flatMap((group) =>
      group.files.map((file) => [file, listedLine(pass, { group, file, chosen })] as const),
    ),
  );
  const listed = [...lines].sort(([left], [right]) => left.localeCompare(right));
  const files = listed.map(([file]) => file);
  const list = path.join(directory, 'files.tsv');
  const out = path.join(directory, 'findings.json');
  writeFileSync(list, listed.map(([, line]) => `${line}\n`).join(''));
  const scope = rules.testingLibrary ? ['--testing-library-scope'] : [];
  const endToEnd = plan.endToEndRoot === undefined ? [] : ['--end-to-end-root', plan.endToEndRoot];
  const types =
    rules.types === undefined
      ? []
      : ['--compiler', rules.types.compiler, '--project', rules.types.project, ...compilers];
  return {
    argumentList: [
      LINT_COMMAND,
      '--files',
      list,
      '--rules',
      [...rules.ids.map(pass.requests.engineRuleName), ...probes].join(','),
      ...scope,
      ...endToEnd,
      ...types,
      ...traceArguments(pass.environment),
      '--out',
      out,
    ],
    files,
    out,
  };
}

function callLimitMs(
  { environment, timeoutMs }: EnginePass,
  rules: EngineRules,
): number | undefined {
  const queued = rules.types !== undefined && sharedTypedServer(environment) !== undefined;
  return queued && timeoutMs !== undefined ? Math.max(timeoutMs, QUEUED_CALL_LIMIT_MS) : timeoutMs;
}

function runEngine(
  pass: EnginePass,
  rules: EngineRules,
  { binary, compilers }: { readonly binary: string; readonly compilers: readonly string[] },
) {
  const timeoutMs = callLimitMs(pass, rules);
  function launch(given: EngineRules) {
    const { argumentList, files, out } = engineArguments(pass, given, compilers);
    return { files, out, run: runEngineSync(argumentList, { binary, timeoutMs }) };
  }
  const { types } = rules;
  return types === undefined
    ? launch(rules)
    : withTypescript7Config(types.project, (project) =>
        launch({ ...rules, types: { ...types, project } }),
      );
}

async function engineLint(pass: EnginePass): Promise<EngineLint> {
  const rules = engineRulesOf(pass);
  const { environment } = pass;
  const { unfilteredKeys, narrowedFiles } = rules;
  if (rules.ids.length + narrowedFiles.size === 0) {
    return {
      environment,
      coverage: NO_COVERAGE,
      narrowedKeys: [],
      unfilteredKeys,
      refused: new Map(),
    };
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    noteMissingEngine(LINT_STEP);
    return engineOutput(pass, rules, { files: filesOfRules(pass.plan, rules.ids), rows: [] });
  }
  return askedEngine(pass, rules, binary);
}

async function askedEngine(
  pass: EnginePass,
  rules: EngineRules,
  binary: string,
): Promise<EngineLint> {
  const { environment } = pass;
  const { narrowedFiles } = rules;
  if (rules.lacksCompiler) {
    noteMissingCompiler();
  }
  const { files, out, run } = await withTypedSessions(
    { environment, fileCount: new Set([...rules.typedFiles, ...narrowedFiles]).size },
    (compilers) => runEngine(pass, rules, { binary, compilers }),
  );
  if (run.status !== 0) {
    noteFailedEngine(LINT_STEP, LINT_COMMAND, run);
  }
  const rows = run.status === 0 ? readEngineFindings(out) : [];
  const filtered = run.status === 0 && answersFor(narrowedFiles, rows);
  return engineOutput(pass, filtered ? { ...rules, unfilteredKeys: false } : rules, {
    files,
    rows,
  });
}

async function engineOutput(
  pass: EnginePass,
  rules: EngineRules,
  { files, rows }: { readonly files: readonly string[]; readonly rows: EngineFinding[] },
): Promise<EngineLint> {
  const { findings, narrowedKeys } = withNarrowedKeys(rows);
  const outside = answeredOutside(pass, findings);
  const refused = await refusedByEveryParser(pass.projectRoot, findings);
  const handedBack = findings.filter(({ file }) => !refused.has(file));
  traceLines(pass.trace, [
    ...fallbackLines(handedBack, outside),
    ...[...refused.keys()].map(refusedLine),
  ]);
  noteUnansweredFiles(findings, { refused, outside, typedFiles: rules.typedFiles });
  const typed = rules.ids.filter(
    (ruleId) => pass.requests.isTypedOnEngine(ruleId) && !isOwnRule(ruleId),
  );
  const answered = [...typedFiles(files, findings, outside), ...refused.keys()];
  const covered = answered.filter((file) => rules.typedFiles.has(file));
  const replay = path.join(pass.directory, 'replay.jsonl');
  const file = parsedFiles(files, findings);
  const sections = { file, ownFile: files, rule: rules.ids, typedFile: covered, typedRule: typed };
  return {
    environment: { ...pass.environment, [ENGINE_FINDINGS_FILE]: replay },
    coverage: { rules: new Set(typed), files: new Set(covered) },
    replay: writtenReplay(replay, { findings, sections }, pass.requests.conditionsHold),
    narrowedKeys,
    unfilteredKeys: rules.unfilteredKeys,
    refused,
  };
}

type ReplayPass = Omit<EnginePass, 'requests'> & {
  readonly loadRequests?: (() => Promise<unknown>) | undefined;
};

export async function engineReplay({
  loadRequests = importEngineRequests,
  ...engine
}: ReplayPass): Promise<EngineLint> {
  return engineLint({ ...engine, requests: await engineRequests(loadRequests) });
}

export async function withEngineLint<Result>(
  pass: Omit<ReplayPass, 'directory'>,
  lint: (engine: EngineLint) => Promise<Result>,
): Promise<Result> {
  const directory = trackTemporaryPath(
    await mkdtemp(path.join(runTemporaryFolder(), 'nitpicker-engine-lint-')),
  );
  try {
    return await lint(await engineReplay({ ...pass, directory, next: 'oxlint' }));
  } finally {
    await rm(directory, { recursive: true, force: true });
    untrackTemporaryPath(directory);
  }
}
