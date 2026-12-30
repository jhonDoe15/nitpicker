import { randomUUID } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { FRESH_MODULES_VARIABLE } from '../../../../shared/processes/run-hosts/fresh-modules.mts';
import { incompatiblePackageMessage } from '../lint-engine/compatibility/incompatible-package.mts';
import { isInvokedModule } from '../typed/output/invoked-module.mts';
import { evaluatedConfig } from './plan/config-data/evaluated-config.mts';
import { withReplayDecorations } from './plan/decorations/group-decorations.mts';
import { type ConfigPlan, configPlan, lintedFiles } from './plan/engine-plan.mts';
import { completePlan, type LintedFiles } from './plan/own-policy/own-policy-plan.mts';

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

type PlanOutput = NonNullable<Parameters<typeof completePlan>[2]> & {
  readonly stdout: TextSink;
  readonly stderr: TextSink;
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
    const lint = { root, patterns, environment: process.env };
    const plan = await completePlan(() => evaluatedPlan(lint), lint, output);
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

/** Plans a lint whose config only ESLint can evaluate, in a process that ends with the plugins it loaded. */
async function evaluatedPlan({ root, patterns, environment }: LintedFiles): Promise<ConfigPlan> {
  const files = await lintedFiles({ root, environment }, patterns);
  if (files.length === 0) {
    return NOTHING_LINTED;
  }
  const { textFor, definition } = await evaluatedConfig(root, wrapperConfigPath, environment);
  const plan = await configPlan({ root, environment }, files, textFor(files));
  return { ...plan, groups: plan.groups.map((group) => withReplayDecorations(group, definition)) };
}
