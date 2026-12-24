import { cases, typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-unanchored-affix-replace.mts';

const ruleTester = typescriptRuleTester();

function prefixed(codes: readonly string[]) {
  return codes.map((code) => ({ code, errors: [{ messageId: 'prefix' as const }] }));
}

ruleTester.run('no-unanchored-affix-replace prefix names', rule, {
  valid: cases([
    "const text = name.replace(5, '');",
    "const text = name.replace(options[root], '');",
    "const text = name.replace(1 + rootDir, '');",
    "const text = name.replace(_, '');",
    "if (file.startsWith(rootDir)) { const rest = file.replace(rootDir, ''); }",
  ]),
  invalid: prefixed([
    "const rest = file.replace(config?.rootDir, '');",
    "const rest = file.replace(rootDir!, '');",
    "const rest = file.replace(rootDir as string, '');",
    "const rest = file.replace(process.cwd(), '');",
    "if (file.replace(rootDir, '')) {}",
    "if (checks[0](rootDir)) { const rest = file.replace(rootDir, ''); }",
  ]),
});
