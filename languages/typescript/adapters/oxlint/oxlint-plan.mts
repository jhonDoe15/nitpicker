import { randomUUID } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { FRESH_MODULES_VARIABLE } from '../../../../shared/processes/run-hosts/fresh-modules.mts';
import { policyPluginsOf, ruleIn } from '../../preset/eslint-config/registry/policy-namespaces.mts';
import { policyRequest } from '../../preset/eslint-config/shipped/policy-request.mts';
import { readLayout } from '../../preset/head-policy.mts';
import { END_TO_END_ROOT } from '../../preset/layout/end-to-end.mts';
import { incompatiblePackageMessage } from '../lint-engine/compatibility/incompatible-package.mts';
import { isInvokedModule } from '../typed/output/invoked-module.mts';
import { evaluatedConfig } from './plan/config-data/evaluated-config.mts';
import { withReplayDecorations } from './plan/decorations/group-decorations.mts';
import { type ConfigPlan, configPlan, lintedFiles, shippedPlan } from './plan/engine-plan.mts';
import { listNativeRules } from './plan/rule-listing.mts';
import { isShippedPolicy } from './plan/shipped-policy.mts';
import { isUnwrappedRule } from './run/replay/decorations/replayed-rules.mts';

const wrapperConfigPath = fileURLToPath(
  checkoutModuleUrl(new URL('../eslint-wrapper.config.mjs', import.meta.url)),
);

const NOTHING_LINTED: ConfigPlan = {
  groups: [],
  noInlineConfig: [],
  typedPluginRules: [],
  ruleMessages: {},
};

type TextSink = { readonly write: (text: string) => unknown };

type PlanOutput = {
  readonly stdout: TextSink;
  readonly stderr: TextSink;
  readonly nativeRules?: typeof listNativeRules;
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
  const [root = '', ...patterns] = args;
  try {
    const plan = await lintPlan({ root, patterns, environment: process.env }, output);
    output.stdout.write(`${JSON.stringify(plan)}\n`);
    return 0;
  } catch (error) {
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
  readonly environment: Environment;
};

async function lintPlan(
  lint: Lint,
  { nativeRules = listNativeRules, layout = readLayout }: PlanOutput,
): Promise<object> {
  const [listed, plan] = await Promise.all([nativeRules(process.env), filePlan(lint)]);
  const endToEnd = layout().isEndToEndTest(`${END_TO_END_ROOT}/`)
    ? { endToEndRoot: END_TO_END_ROOT }
    : {};
  return { ...plan, ...endToEnd, nativeRules: listed };
}

async function ownPolicyPlan({ root, patterns, environment }: Lint): Promise<ConfigPlan> {
  const plan = await shippedPlan(
    { root, environment },
    patterns,
    await policyRequest(root, environment),
  );
  const ruleIds = plan.groups.flatMap(({ rules }) => Object.keys(rules));
  const plugins = await policyPluginsOf(ruleIds.filter((ruleId) => !isUnwrappedRule(ruleId)));
  const definition = (ruleId: string): unknown => ruleIn(plugins, ruleId);
  return { ...plan, groups: plan.groups.map((group) => withReplayDecorations(group, definition)) };
}

async function filePlan(lint: Lint): Promise<ConfigPlan> {
  const { root, patterns, environment } = lint;
  if (isShippedPolicy(environment)) {
    return ownPolicyPlan(lint);
  }
  const files = await lintedFiles({ root, environment }, patterns);
  if (files.length === 0) {
    return NOTHING_LINTED;
  }
  const { textFor, definition } = await evaluatedConfig(root, wrapperConfigPath, environment);
  const plan = await configPlan({ root, environment }, files, textFor(files));
  return { ...plan, groups: plan.groups.map((group) => withReplayDecorations(group, definition)) };
}
