import { SERVICE_LOCATOR_LOOKUP } from '../../../catalog/rules/ids/ast-rule-ids.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import type { RuleHint } from '../hint-types.mts';

const WRAPPED = /^(.+?) via (.+) in (\S+)$/u;
const FAILURE =
  'hides what this code needs and fails only when it runs, if the registration is missing';

function describeLookup(subject: string): string {
  const wrapped = WRAPPED.exec(subject);
  if (wrapped === null) {
    return `\`${subject}\` looks a service up in a dependency-injection container, which ${FAILURE}`;
  }
  const [, helper = '', lookup = '', file = ''] = wrapped;
  return `\`${helper}()\` looks a service up in a dependency-injection container behind a helper: it calls \`${lookup}\` in ${file}, which ${FAILURE}`;
}

export const LOCATOR_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [SERVICE_LOCATOR_LOOKUP],
    describe: describeLookup,
    allowed:
      'Take the dependency as an argument typed with the narrow protocol the code needs, and resolve it once in the composition root (`main.py`, a `composition_root/` package, a `create_app` factory, or a file listed in "layout.entryPoints"). `@inject` with `Provide[...]` is the allowed wiring, and a lookup in an `injector.Module` or `Provider` or inside a registration factory (`di[Mailer] = lambda di: Mailer(di[Config])`, `container.register(Mailer, factory=make_mailer)`) is composition code.',
  },
];
