import { writeFileSync } from 'node:fs';
import { mkdtemp, rm } from 'node:fs/promises';
import path from 'node:path';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import {
  type EngineFinding,
  parsedFiles,
  fallbackLines,
  readEngineFindings,
  type Trace,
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
import { trackTemporaryPath, untrackTemporaryPath } from '../../typed/tooling.mts';
import { withTypescript7Config } from '../../typecheck/removed-options/typescript7-config.mts';
import type { OxlintPlan, PlanGroup } from '../plan/oxlint-shapes.mts';
import { residualRules, type TypedCoverage, typedGroups } from '../plan/typed-groups.mts';
import { reactSettings } from '../plan/react-version.mts';
import { withTypedSessions } from './typed-sessions/typed-sessions.mts';
import { type TypesSource, typesSource } from './typed-sessions/types-source.mts';
import {
  filesToNarrow,
  NARROWED_KEYS_RULE,
  withNarrowedKeys,
} from './narrowed-keys/narrowed-keys.mts';
import { answeredOutside } from './outside-project/outside-project.mts';
import { refusedByEveryParser, refusedLine } from './refused/refused-files.mts';
import { type NodeReplay, writtenReplay } from './replay/node-replay.mts';
import {
  noteFailedEngine,
  noteMissingEngine,
} from '../../../../../shared/engine/notices/notice-scope.mts';
import {
  isTestingLibraryRule,
  testingLibraryOnEngine,
  UTILS_MODULE_SETTING,
} from './testing-library/testing-library-scope.mts';
import {
  type EngineRequests,
  engineRequests,
  importEngineRequests,
  thirdPartyRulesOnEngine,
} from './requests/engine-requests.mts';
import { filesOfRules, LINT_COMMAND, LINT_STEP } from './requests/lint-step.mts';

type EnginePass = {
  readonly plan: OxlintPlan;
  readonly projectRoot: string;
  readonly projectConfigPath: string | undefined;
  readonly environment: Environment;
  readonly timeoutMs: number | undefined;
  readonly directory: string;
  readonly requests: EngineRequests;
  readonly trace?: Trace | undefined;
  readonly parityOracle?: 'javascript-rules' | undefined;
  readonly oxlintFollows?: boolean;
};

type EngineLint = {
  readonly environment: Environment;
  readonly coverage: TypedCoverage;
  readonly replay?: NodeReplay | undefined;
  readonly narrowedKeys: readonly EngineFinding[];
};

const NO_COVERAGE: TypedCoverage = { rules: new Set(), files: new Set() };

type EngineRules = {
  readonly ids: readonly string[];
  readonly testingLibrary: boolean;
  readonly types: TypesSource | undefined;
  readonly typedFiles: ReadonlySet<string>;
  readonly narrowedFiles: ReadonlySet<string>;
};

const TYPED_SWITCH = 'NITPICKER_TYPED_LINT_ENGINE';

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

function pluginRulesOnEngine(
  groups: readonly PlanGroup[],
  { engineRuleName, runsOnEngine }: EngineRequests,
): string[] {
  const settings = groups.flatMap((group) => Object.entries(group.rules));
  const named = settings.filter(([ruleId]) => engineRuleName(ruleId) !== ruleId);
  const javascript = new Set(
    named.filter((entry) => !runsOnEngine(entry)).map(([ruleId]) => ruleId),
  );
  return [...new Set(named.map(([ruleId]) => ruleId))].filter((id) => !javascript.has(id));
}

function engineRulesOf(pass: EnginePass): EngineRules {
  const { plan, requests } = pass;
  const testingLibrary = testingLibraryOnEngine(plan.groups);
  const ruleIds = plan.groups.flatMap((group) => Object.keys(group.rules));
  const library = testingLibrary ? ruleIds.filter(requests.isTestingLibraryRuleOnEngine) : [];
  const plugin = [
    ...pluginRulesOnEngine(plan.groups, requests),
    ...new Set(ruleIds.filter(requests.isReactXRuleOnEngine)),
    ...thirdPartyRulesOnEngine(plan.groups, requests),
  ];
  const groups = typedGroups(
    plan,
    pass.environment[TYPED_SWITCH],
    new Set(plugin.filter(requests.isTypedOnEngine)),
  );
  const wanted = new Set(groups.flatMap((group) => residualRules(plan, group)));
  const types = wanted.size > 0 ? typesSource(pass) : undefined;
  const narrows = types !== undefined && pass.oxlintFollows === true;
  const usable = plugin.filter(
    (ruleId) => !requests.isTypedOnEngine(ruleId) || (types !== undefined && wanted.has(ruleId)),
  );
  return {
    ids: [...new Set([...library, ...usable])].sort(),
    testingLibrary,
    types,
    typedFiles: new Set(types === undefined ? [] : groups.flatMap((group) => group.files)),
    narrowedFiles: narrows ? filesToNarrow(plan, pass.environment) : new Set(),
  };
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
  if (pass.parityOracle === 'javascript-rules' || rules.ids.length === 0) {
    return { environment: pass.environment, coverage: NO_COVERAGE, narrowedKeys: [] };
  }
  const binary = findEngine(pass.environment);
  if (binary === undefined) {
    noteMissingEngine(LINT_STEP);
    return engineOutput(pass, rules, { files: filesOfRules(pass.plan, rules.ids), rows: [] });
  }
  const { files, out, run } = await withTypedSessions(
    {
      environment: pass.environment,
      fileCount: new Set([...rules.typedFiles, ...rules.narrowedFiles]).size,
    },
    (compilers) => runEngine(pass, rules, { binary, compilers }),
  );
  if (run.status !== 0) {
    noteFailedEngine(LINT_STEP, LINT_COMMAND, run);
  }
  const rows = run.status === 0 ? readEngineFindings(out) : [];
  return engineOutput(pass, rules, { files, rows });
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
  traceLines(pass.trace, [...fallbackLines(handedBack, outside), ...[...refused].map(refusedLine)]);
  const typed = rules.ids.filter(pass.requests.isTypedOnEngine);
  const answered = [...typedFiles(files, findings, outside), ...refused];
  const covered = answered.filter((file) => rules.typedFiles.has(file));
  const replay = path.join(pass.directory, 'replay.jsonl');
  const file = parsedFiles(files, findings);
  const sections = { file, rule: rules.ids, typedFile: covered, typedRule: typed };
  return {
    environment: { ...pass.environment, [ENGINE_FINDINGS_FILE]: replay },
    coverage: { rules: new Set(typed), files: new Set(covered) },
    replay: writtenReplay(replay, { findings, sections }, pass.requests.conditionsHold),
    narrowedKeys,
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
    return await lint(await engineReplay({ ...pass, directory, oxlintFollows: true }));
  } finally {
    await rm(directory, { recursive: true, force: true });
    untrackTemporaryPath(directory);
  }
}
