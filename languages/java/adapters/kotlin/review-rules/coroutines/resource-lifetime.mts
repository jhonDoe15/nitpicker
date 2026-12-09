import { CHILD_OUTLIVES_RESOURCE_RULE } from '../../../../catalog/kotlin/rules/source-rule-names.mts';
import type { KotlinFile } from '../typed/kotlin-fact-types.mts';
import type { ImportResolver, UseLaunch } from '../typed/kotlin-flow-types.mts';
import type { ReviewFinding, RuleOptions } from '../typed/review-finding-types.mts';
import {
  importResolver,
  isGlobalScopeAlias,
  isScope,
  isScopeClass,
  isScopeExtension,
  launchBuilder,
} from './coroutine-names.mts';

function message({
  builder,
  resource,
  scope,
}: {
  builder: string;
  resource: string;
  scope: string;
}): string {
  return `\`${builder}\` starts a child coroutine in ${scope}, which keeps running after this \`use\` block, and the child reads \`${resource}\`; \`use\` closes the resource when the block ends, so the child can run on a closed resource. Start the child inside \`coroutineScope { ... }\` or \`supervisorScope { ... }\` in the block, wait for the launched job before the block ends (\`job.join()\`, \`deferred.await()\` or \`joinAll(...)\`, outside any \`if\`, loop or \`catch\` that the launch is not in), or open and close the resource inside the child (\`scope.launch { open().use { ... } }\`).`;
}

const CHILD_LIFETIME_MESSAGES: Record<string, string> = {
  [CHILD_OUTLIVES_RESOURCE_RULE]: message({
    builder: 'launch',
    resource: '<resource>',
    scope: 'an outer scope',
  }),
};

function scopeDescription({ scope, implicit }: UseLaunch): string {
  return scope === undefined
    ? `the ${implicit === 'builder' ? "enclosing coroutine builder's scope" : 'enclosing CoroutineScope'}`
    : `\`${scope}\``;
}

function outerScope(file: KotlinFile, resolves: ImportResolver, launch: UseLaunch): boolean {
  if (launch.scope !== undefined) {
    return (
      isScope(resolves, file, launch.scopeType) ||
      (launch.scopeType === undefined && isGlobalScopeAlias(resolves, launch.scope))
    );
  }
  if (launch.implicit === 'builder') {
    return true;
  }
  if (launch.implicit === 'class') {
    return isScopeClass(resolves, file, launch.owner);
  }
  return launch.implicit === 'extension' && isScopeExtension(resolves);
}

function isStandardUse(file: KotlinFile): boolean {
  return !file.functions.some(({ name }) => name === 'use');
}

export function childLifetimeFindings(
  files: KotlinFile[],
  { finding }: RuleOptions,
): ReviewFinding[] {
  return files
    .filter((file) => isStandardUse(file))
    .flatMap((file) => {
      const resolves = importResolver(file);
      return (file.useLaunches ?? []).flatMap((launch) => {
        const builder = launchBuilder(resolves, launch.launch);
        return builder !== undefined && outerScope(file, resolves, launch)
          ? [
              finding({
                tool: 'kotlin-source',
                rule: CHILD_OUTLIVES_RESOURCE_RULE,
                file: file.file,
                line: launch.line,
                symbol: `${launch.owner === undefined ? '' : `${launch.owner}.`}${launch.function}:${launch.opened}:${builder}`,
                message: message({ ...launch, builder, scope: scopeDescription(launch) }),
              }),
            ]
          : [];
      });
    });
}

export const kotlinSourceRules = { messages: CHILD_LIFETIME_MESSAGES };
