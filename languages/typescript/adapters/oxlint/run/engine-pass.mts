import { writeFileSync } from 'node:fs';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import {
  parsedFiles,
  fallbackLines,
  readEngineFindings,
  type Trace,
  traceArguments,
  traceLines,
  typedFiles,
} from '../../../../../shared/engine/engine-rows.mts';
import { runEngineSync } from '../../../../../shared/engine/engine-run.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { ENGINE_FINDINGS_FILE } from '../../../../../shared/engine/engine-findings-file.mts';
import {
  QUEUED_CALL_LIMIT_MS,
  sharedTypedServer,
} from '../../../../../shared/engine/typed-server/typed-server.mts';
import { trackTemporaryPath, untrackTemporaryPath } from '../../typed/tooling.mts';
import { isFile } from '../../../../../shared/filesystem.mts';
import { withTypescript7Config } from '../../typecheck/removed-options/typescript7-config.mts';
import { configuredCompiler, nativeCompilerPath } from '../../typed-engine/compiler-binary.mts';
import type { OxlintPlan, PlanGroup } from '../plan/oxlint-shapes.mts';
import { residualRules, type TypedCoverage, typedGroups } from '../plan/typed-groups.mts';
import { reactSettings } from '../plan/react-version.mts';
import { answeredOutside } from './outside-project/outside-project.mts';
import { refusedByEveryParser, refusedLine } from './refused/refused-files.mts';
import { type NodeReplay, writtenReplay } from './replay/node-replay.mts';
import {
  browserTestRulesOnEngine,
  type EngineRequests,
  engineRequests,
  functionalRulesOnEngine,
  importEngineRequests,
  regexpRulesOnEngine,
} from './requests/engine-requests.mts';

type EnginePass = {
  readonly plan: OxlintPlan;
  readonly projectRoot: string;
  readonly projectConfigPath: string | undefined;
  readonly environment: Environment;
  readonly timeoutMs: number | undefined;
  readonly directory: string;
  readonly requests: EngineRequests;
  readonly trace?: Trace | undefined;
};

type EngineLint = {
  readonly environment: Environment;
  readonly coverage: TypedCoverage;
  readonly replay?: NodeReplay | undefined;
};

const NO_COVERAGE: TypedCoverage = { rules: new Set(), files: new Set() };

const TESTING_LIBRARY_PREFIX = 'testing-library/';
const UTILS_MODULE_SETTING = 'testing-library/utils-module';

type EngineRules = {
  readonly ids: readonly string[];
  readonly testingLibrary: boolean;
  readonly types: TypesSource | undefined;
  readonly typedFiles: ReadonlySet<string>;
};

const TYPED_SWITCH = 'NITPICKER_TYPED_LINT_ENGINE';

type TypesSource = { readonly compiler: string; readonly project: string };

function isTestingLibraryRule(ruleId: string): boolean {
  return ruleId.startsWith(TESTING_LIBRARY_PREFIX);
}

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
    ...requests.browserTestSettings(group, chosen),
  ].join('\t');
}

function hasEngineSettings(group: PlanGroup): boolean {
  const settings = group.settings;
  const others = Object.keys(settings ?? {}).filter(
    (key) => key.startsWith(TESTING_LIBRARY_PREFIX) && key !== UTILS_MODULE_SETTING,
  );
  const value = fieldOf(group.settings, UTILS_MODULE_SETTING);
  return others.length === 0 && (value === undefined || typeof value === 'string');
}

function testingLibraryOnEngine(groups: readonly PlanGroup[]): boolean {
  const testGroups = groups.filter((group) => Object.keys(group.rules).some(isTestingLibraryRule));
  return testGroups.length > 0 && testGroups.every(hasEngineSettings);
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

function typesSource(pass: EnginePass): TypesSource | undefined {
  const { projectRoot, projectConfigPath, environment } = pass;
  const compiler = nativeCompilerPath({ compiler: configuredCompiler(environment), environment });
  const project = projectConfigPath ?? path.join(projectRoot, 'tsconfig.json');
  return compiler === undefined || !isFile(project) ? undefined : { compiler, project };
}

function engineRulesOf(pass: EnginePass): EngineRules {
  const { plan, requests } = pass;
  const testingLibrary = testingLibraryOnEngine(plan.groups);
  const ruleIds = plan.groups.flatMap((group) => Object.keys(group.rules));
  const library = testingLibrary ? ruleIds.filter(requests.isTestingLibraryRuleOnEngine) : [];
  const plugin = [
    ...pluginRulesOnEngine(plan.groups, requests),
    ...new Set(ruleIds.filter(requests.isReactXRuleOnEngine)),
    ...regexpRulesOnEngine(plan.groups, requests),
    ...functionalRulesOnEngine(plan.groups, requests),
    ...requests.vitestRulesOnEngine(plan.groups),
    ...browserTestRulesOnEngine(plan.groups, requests),
  ];
  const groups = typedGroups(
    plan,
    pass.environment[TYPED_SWITCH],
    new Set(plugin.filter(requests.isTypedOnEngine)),
  );
  const wanted = new Set(groups.flatMap((group) => residualRules(plan, group)));
  const types = wanted.size > 0 ? typesSource(pass) : undefined;
  const usable = plugin.filter(
    (ruleId) => !requests.isTypedOnEngine(ruleId) || (types !== undefined && wanted.has(ruleId)),
  );
  return {
    ids: [...new Set([...library, ...usable])].sort(),
    testingLibrary,
    types,
    typedFiles: new Set(types === undefined ? [] : groups.flatMap((group) => group.files)),
  };
}

function engineArguments(
  pass: EnginePass,
  rules: EngineRules,
): { readonly argumentList: string[]; readonly files: string[]; readonly out: string } {
  const { plan, directory } = pass;
  const chosen = new Set(rules.ids);
  const groups = plan.groups.filter((group) =>
    Object.keys(group.rules).some((id) => chosen.has(id)),
  );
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
      : [
          '--compiler',
          rules.types.compiler,
          '--project',
          rules.types.project,
          ...serverArguments(pass),
        ];
  return {
    argumentList: [
      'typescript-lint',
      '--files',
      list,
      '--rules',
      rules.ids.map(pass.requests.engineRuleName).join(','),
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

function serverArguments({ environment }: EnginePass): string[] {
  const server = sharedTypedServer(environment);
  return server === undefined ? [] : ['--server', server];
}

function callLimitMs(
  { environment, timeoutMs }: EnginePass,
  rules: EngineRules,
): number | undefined {
  const queued = rules.types !== undefined && sharedTypedServer(environment) !== undefined;
  return queued && timeoutMs !== undefined ? Math.max(timeoutMs, QUEUED_CALL_LIMIT_MS) : timeoutMs;
}

function runEngine(pass: EnginePass, rules: EngineRules, binary: string) {
  const timeoutMs = callLimitMs(pass, rules);
  function launch(given: EngineRules) {
    const { argumentList, files, out } = engineArguments(pass, given);
    return { files, out, run: runEngineSync(argumentList, { binary, timeoutMs }) };
  }
  const { types } = rules;
  return types === undefined
    ? launch(rules)
    : withTypescript7Config(types.project, (project) =>
        launch({ ...rules, types: { ...types, project } }),
      );
}

function engineLint(pass: EnginePass): EngineLint {
  const unchanged = { environment: pass.environment, coverage: NO_COVERAGE };
  const rules = engineRulesOf(pass);
  const binary = findEngine(pass.environment);
  if (binary === undefined || rules.ids.length === 0) {
    return unchanged;
  }
  const { files, out, run } = runEngine(pass, rules, binary);
  return run.status === 0 ? engineOutput(pass, rules, { files, out }) : unchanged;
}

function engineOutput(
  pass: EnginePass,
  rules: EngineRules,
  { files, out }: Pick<ReturnType<typeof runEngine>, 'files' | 'out'>,
): EngineLint {
  const findings = readEngineFindings(out);
  const outside = answeredOutside(pass, findings);
  const refused = refusedByEveryParser(pass.projectRoot, findings);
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
    await mkdtemp(path.join(tmpdir(), 'nitpicker-engine-lint-')),
  );
  try {
    return await lint(await engineReplay({ ...pass, directory }));
  } finally {
    await rm(directory, { recursive: true, force: true });
    untrackTemporaryPath(directory);
  }
}
