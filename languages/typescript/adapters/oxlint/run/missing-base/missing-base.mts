import path from 'node:path';
import { noteEngineNotice } from '../../../../../../shared/engine/notices/notice-scope.mts';
import { typescriptApi } from '../../../typed/typescript-program.mts';
import { nativeRuleIndex, translateRule } from '../../oxlint-translation.mts';
import type { OxlintPlan } from '../../plan/oxlint-shapes.mts';
import type { StartedPlan } from '../../plan/planned-lint.mts';

const ts = typescriptApi();

const UNREADABLE_FILE = 5083;
const FILE_NOT_FOUND = 6053;
const MISSING_CODES = new Set([UNREADABLE_FILE, FILE_NOT_FOUND]);
const STEP = {
  step: 'lint-types',
  tool: 'eslint-lint',
  label: 'type-aware lint',
  unchecked: 'The lint rules that need types',
};

/** The first tsconfig in the `extends` chain that is not there, such as one a framework has yet to generate. */
export function missingBaseOf(configPath: string | undefined): string | undefined {
  if (configPath === undefined || !ts.sys.fileExists(configPath)) {
    return undefined;
  }
  const { config } = ts.readConfigFile(configPath, (file) => ts.sys.readFile(file));
  const { errors } = ts.parseJsonConfigFileContent(
    { ...config, include: [], files: [] },
    ts.sys,
    path.dirname(configPath),
    undefined,
    configPath,
  );
  const missing = errors.find(({ code }) => MISSING_CODES.has(code));
  if (missing === undefined) {
    return undefined;
  }
  const message = ts.flattenDiagnosticMessageText(missing.messageText, ' ');
  const file = /'(?<file>.+)'/u.exec(message)?.groups?.['file'];
  return file === undefined ? undefined : namedFrom(path.dirname(configPath), file);
}

function namedFrom(directory: string, file: string): string {
  return path.isAbsolute(file) ? path.relative(directory, file).replaceAll('\\', '/') : file;
}

export function withoutTypedRules(plan: OxlintPlan): OxlintPlan {
  const nativeRules = nativeRuleIndex(plan.nativeRules);
  const typedOwn = new Set(plan.typedPluginRules);
  function isTyped(ruleId: string): boolean {
    return typedOwn.has(ruleId) || translateRule(ruleId, { nativeRules }).typeAware;
  }
  return {
    ...plan,
    typedPluginRules: [],
    groups: plan.groups.map((group) => ({
      ...group,
      rules: Object.fromEntries(Object.entries(group.rules).filter(([ruleId]) => !isTyped(ruleId))),
    })),
  };
}

async function untyped(settled: StartedPlan['settled']): StartedPlan['settled'] {
  const [plan] = await settled;
  return [
    plan.status === 'rejected'
      ? plan
      : { status: 'fulfilled', value: withoutTypedRules(plan.value) },
  ];
}

/**
 * The plan of a lint whose tsconfig cannot be read: the rules that need no types. The run is reported as incomplete,
 * with the file to generate.
 */
export function planWithoutTypes(plan: StartedPlan, missing: string): StartedPlan {
  noteEngineNotice({
    ...STEP,
    failed: true,
    reason: `the tsconfig extends '${missing}', which does not exist`,
    advice: 'Generate it (for example with "svelte-kit sync" or "nuxt prepare") and run again.',
  });
  return { settled: untyped(plan.settled), typedFiles: Promise.resolve(undefined) };
}
