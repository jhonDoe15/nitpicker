import {
  MOCK_WITHOUT_SPEC,
  PATCH_MISSES_LOOKUP,
  INTERNAL_MODULE_PATCH,
} from '../../../catalog/rules/ids/test-rule-ids.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import type { RuleHint } from '../hint-types.mts';

const LOOKED_UP = /^(\S+) \(looked up as (\S+)\)$/u;

function specDescription(subject: string): string {
  return subject.startsWith('patch of ')
    ? `The ${subject} has no \`autospec\`, so the replacement accepts any call and keeps passing when the signature changes`
    : `\`${subject}\` has no spec, so it answers any attribute and any call and keeps passing when the class changes`;
}

function lookupDescription(subject: string): string {
  const match = LOOKED_UP.exec(subject);
  if (match === null) {
    return `\`${subject}\` is patched where it is defined, not where the code looks it up`;
  }
  const [, defined = '', looked = ''] = match;
  return `The patch replaces \`${defined}\` where it is defined, but the code under test looks it up as \`${looked}\`, which still holds the original`;
}

export const MOCK_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [MOCK_WITHOUT_SPEC],
    describe: specDescription,
    allowed:
      'Give the stand-in the shape of what it replaces: `Mock(spec=Mailer)` or `create_autospec(Mailer, instance=True)` for a mock, `patch("shop.checkout.send", autospec=True)` or `new=` with a fake for a patch, or pass a hand-written fake.',
  },
  {
    tool: RULES_TOOL,
    rules: [PATCH_MISSES_LOOKUP],
    describe: lookupDescription,
    allowed:
      'Patch the name in the module that looks it up (`patch("shop.checkout.send")` after `from shop.mailer import send` in `shop.checkout`), or have that module import the module (`from shop import mailer`, then `mailer.send(...)`).',
  },
  {
    tool: RULES_TOOL,
    rules: [INTERNAL_MODULE_PATCH],
    describe: (subject: string) =>
      `The test replaces \`${subject}\`, code of the project itself, by patching it where it lives, so it is tied to the module layout and the real wiring is never exercised`,
    allowed:
      'Take the collaborator as a parameter or constructor argument and pass a fake: `Checkout(FakeMailer()).pay()` or `bill(order, mailer=FakeMailer())`. Patch only third-party and standard-library targets (`time.sleep`, `requests.get`). An exception fits only for code that cannot take a parameter, such as a module-level singleton read at import time or a framework hook.',
  },
];
