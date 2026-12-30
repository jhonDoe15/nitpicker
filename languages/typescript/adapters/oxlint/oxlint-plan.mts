import { randomUUID } from 'node:crypto';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { listNativeRules } from './plan/rule-listing.mts';
import { readLayout } from '../../preset/head-policy.mts';
import { END_TO_END_ROOT } from '../../preset/layout/end-to-end.mts';
import { isInvokedModule } from '../typed/output/invoked-module.mts';
import { incompatiblePackageMessage } from '../lint-engine/compatibility/incompatible-package.mts';
import { fieldOf, fieldsOf } from '../../../../shared/values/readers.mts';
import { omitted } from '../../../../shared/config.mts';
import { configResolver, SharedResolverRefused } from './plan/configs/config-resolver.mts';
import { candidateFiles, normalizedFiles } from './plan/configs/candidate-files.mts';
import {
  type MetadataProjects,
  hasDecoratorNode,
  metadataProjects,
  metadataRulesOf,
} from './plan/decorated-files.mts';
import { RUN_ALONE_STATUS } from '../../../../shared/processes/run-hosts/run-host-client.mts';
import { FRESH_MODULES_VARIABLE } from '../../../../shared/processes/run-hosts/fresh-modules.mts';
import { withReplayDecorations } from './plan/decorations/group-decorations.mts';
import { isOwnRule, type ReplayDecorations } from './run/replay/decorations/replayed-rules.mts';
import { isTypeScriptFile, planWriter } from './plan/early/early-types.mts';

const RULES = 'rules';

type Settings = Readonly<Record<string, unknown>>;

type GroupSettings = {
  readonly rules: Settings;
  readonly globals: Readonly<Record<string, string>>;
  readonly settings: unknown;
  readonly programRules?: readonly string[];
  readonly replayDecorations?: ReplayDecorations;
};

type Group = GroupSettings & { readonly files: string[] };

type KeyedSettings = { readonly settings: GroupSettings; readonly key: string };

type Derived = {
  readonly plain: KeyedSettings;
  readonly decorated: KeyedSettings;
  readonly metadataRules: readonly string[];
  readonly noInlineConfig: boolean;
};

type Plan = {
  readonly groups: Map<string, Group>;
  readonly noInlineConfig: string[];
  readonly typedPluginRules: Set<string>;
  readonly ruleMessages: Record<string, unknown>;
  readonly metadataProjects: MetadataProjects;
  readonly derived: WeakMap<object, Derived>;
  readonly onTypes: () => void;
};

const wrapperConfigPath = fileURLToPath(
  checkoutModuleUrl(new URL('../eslint-wrapper.config.mjs', import.meta.url)),
);

type TextSink = { readonly write: (text: string) => unknown };

type PlanOutput = {
  readonly stdout: TextSink;
  readonly stderr: TextSink;
  readonly nativeRules?: typeof listNativeRules;
  readonly resolver?: typeof configResolver;
  readonly layout?: typeof readLayout;
};

if (isInvokedModule(import.meta.url)) {
  process.exitCode = await planned(process.argv.slice(2), process);
}

/** Plans one package in a host that serves several packages: its configuration modules are evaluated afresh. */
export async function hostedRun(args: readonly string[], output: PlanOutput): Promise<number> {
  process.env[FRESH_MODULES_VARIABLE] = randomUUID();
  return planned(args, output);
}

async function planned(args: readonly string[], output: PlanOutput): Promise<number> {
  const [projectRoot = '', ...patterns] = args;
  try {
    const { usesTypes, end } = planWriter(output.stdout);
    end(await lintPlan({ root: projectRoot, patterns, onTypes: usesTypes }, output));
    return 0;
  } catch (error) {
    if (error instanceof SharedResolverRefused) {
      return RUN_ALONE_STATUS;
    }
    output.stderr.write(`oxlint planning failed: ${planningFailure(error)}\n`);
    return 2;
  }
}

function planningFailure(error: unknown): string {
  if (!(error instanceof Error)) {
    return String(error);
  }
  return incompatiblePackageMessage(error.stack ?? '', { cwd: process.cwd() }) ?? error.message;
}

type Lint = {
  readonly root: string;
  readonly patterns: readonly string[];
  readonly onTypes?: (typeScriptFiles: () => number) => void;
};

async function lintPlan(
  lint: Lint,
  { nativeRules = listNativeRules, resolver = configResolver, layout = readLayout }: PlanOutput,
) {
  const [listed, plan] = await Promise.all([
    nativeRules(process.env),
    filePlan(lint, () =>
      resolver(lint.root, wrapperConfigPath, process.env[FRESH_MODULES_VARIABLE]),
    ),
  ]);
  const endToEnd = layout().isEndToEndTest(`${END_TO_END_ROOT}/`)
    ? { endToEndRoot: END_TO_END_ROOT }
    : {};
  return { ...plan, ...endToEnd, nativeRules: listed };
}

type ConfigOf = (file: string) => Promise<unknown>;

type FilePlan = {
  readonly groups: readonly Group[];
  readonly noInlineConfig: readonly string[];
  readonly typedPluginRules: readonly string[];
  readonly ruleMessages: Record<string, unknown>;
};

/** Plans the files of a lint, and says when a rule that is on for one of them asks the engine about types. */
export function filePlan(
  { root, patterns, onTypes }: Lint,
  resolver: () => Promise<ConfigOf>,
): Promise<FilePlan> {
  return plannedFiles({ root, files: candidateFiles(root, patterns), onTypes }, resolver);
}

export function listedFilePlan(
  root: string,
  files: readonly string[],
  resolver: () => Promise<ConfigOf>,
): Promise<FilePlan> {
  return plannedFiles({ root, files: normalizedFiles(files) }, resolver);
}

type FilesToPlan = {
  readonly root: string;
  readonly files: readonly string[];
  readonly onTypes?: Lint['onTypes'] | undefined;
};

async function plannedFiles(
  { root, files, onTypes }: FilesToPlan,
  resolver: () => Promise<ConfigOf>,
): Promise<FilePlan> {
  let configOf: ConfigOf | undefined;
  const plan: Plan = {
    groups: new Map(),
    noInlineConfig: [],
    typedPluginRules: new Set(),
    ruleMessages: {},
    metadataProjects: metadataProjects(),
    derived: new WeakMap(),
    onTypes: () => onTypes?.(() => files.filter(isTypeScriptFile).length),
  };
  for (const file of files) {
    configOf ??= await resolver();
    const config = await configOf(file);
    if (config !== undefined) {
      addFile(plan, { root, file }, config);
    }
  }
  return {
    groups: [...plan.groups.values()],
    noInlineConfig: plan.noInlineConfig,
    typedPluginRules: [...plan.typedPluginRules],
    ruleMessages: plan.ruleMessages,
  };
}

function addFile(plan: Plan, { root, file }: { root: string; file: string }, config: unknown) {
  const derived = derivedConfig(plan, config);
  const decorated = derived.metadataRules.length > 0 && hasDecoratorNode(path.join(root, file));
  addToGroup(plan.groups, file, decorated ? derived.decorated : derived.plain);
  if (derived.noInlineConfig) {
    plan.noInlineConfig.push(file);
  }
}

function derivedConfig(plan: Plan, config: unknown): Derived {
  const key = typeof config === 'object' && config !== null ? config : {};
  const known = plan.derived.get(key);
  if (known !== undefined) {
    return known;
  }
  const rules = enabledRules(fieldOf(config, RULES));
  const metadataRules = metadataRulesOf(plan.metadataProjects, config, rules);
  const plain: GroupSettings = withReplayDecorations(
    {
      rules,
      globals: sortedGlobals(fieldOf(fieldOf(config, 'languageOptions'), 'globals')),
      settings: fieldOf(config, 'settings') ?? {},
    },
    (ruleId) => ruleDefinition(config, ruleId),
  );
  const typedRules = typedRulesOf(config, rules);
  for (const ruleId of typedRules) {
    plan.typedPluginRules.add(ruleId);
  }
  if (typedRules.some(isOwnRule)) {
    plan.onTypes();
  }
  addRuleMessages(plan.ruleMessages, config, rules);
  const derived: Derived = {
    plain: keyed(plain),
    decorated: keyed({ ...plain, rules: omitted(rules, metadataRules) }),
    metadataRules,
    noInlineConfig: fieldOf(fieldOf(config, 'linterOptions'), 'noInlineConfig') === true,
  };
  plan.derived.set(key, derived);
  return derived;
}

function keyed(settings: GroupSettings): KeyedSettings {
  return { settings, key: JSON.stringify(settings) };
}

function enabledRules(rules: unknown = {}): Settings {
  return Object.fromEntries(
    Object.entries(fieldsOf(rules))
      .filter(([, setting]) => severityOf(setting) !== 0)
      .sort(([left], [right]) => left.localeCompare(right)),
  );
}

function severityOf(setting: unknown): unknown {
  const severity: unknown = Array.isArray(setting) ? setting[0] : setting;
  return severity === 'off' ? 0 : severity;
}

function sortedGlobals(globals: unknown = {}): Readonly<Record<string, string>> {
  return Object.fromEntries(
    Object.entries(fieldsOf(globals))
      .map(([name, value]) => [name, globalAccess(value)] as const)
      .sort(([left], [right]) => left.localeCompare(right)),
  );
}

function globalAccess(value: unknown): string {
  if (value === true || value === 'writable' || value === 'writeable') {
    return 'writable';
  }
  if (value === 'off') {
    return 'off';
  }
  return 'readonly';
}

function addToGroup(groups: Map<string, Group>, file: string, { settings, key }: KeyedSettings) {
  const group = groups.get(key) ?? { files: [], ...settings };
  group.files.push(file);
  groups.set(key, group);
}

export function ruleDefinition(config: unknown, ruleId: string): unknown {
  const separator = ruleId.lastIndexOf('/');
  const plugins = fieldOf(config, 'plugins');
  if (separator === -1) {
    return fieldOf(fieldOf(fieldOf(plugins, '@'), RULES), ruleId);
  }
  return fieldOf(
    fieldOf(fieldOf(plugins, ruleId.slice(0, separator)), RULES),
    ruleId.slice(separator + 1),
  );
}

function typedRulesOf(config: unknown, rules: Settings) {
  return Object.keys(rules).filter(
    (ruleId) =>
      fieldOf(
        fieldOf(fieldOf(ruleDefinition(config, ruleId), 'meta'), 'docs'),
        'requiresTypeChecking',
      ) === true,
  );
}

function addRuleMessages(ruleMessages: Record<string, unknown>, config: unknown, rules: Settings) {
  for (const ruleId of Object.keys(rules)) {
    ruleMessages[ruleId] ??=
      fieldOf(fieldOf(ruleDefinition(config, ruleId), 'meta'), 'messages') ?? {};
  }
}
