import { cases, typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { prefixed } from './test-support/prefixed.mts';

const ruleTester = typescriptRuleTester();

ruleTester.run('no-unanchored-affix-replace prefix names', {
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
