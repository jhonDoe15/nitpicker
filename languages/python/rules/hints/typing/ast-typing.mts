import {
  TYPE_CAST,
  EXPLICIT_ANY,
  PYDANTIC_BOUNDARY,
  NO_TYPE_CHECK,
  NOT_TYPE_CHECKING,
  STUB_BESIDE_SOURCE,
  HANDWRITTEN_BOUNDARY_GUARD,
  ANY_IN_DOMAIN,
  PYDANTIC_ANY_FIELD,
  PYDANTIC_EXTRA_ALLOW,
} from '../../../catalog/rules/ids/code-rule-ids.mts';
import type { Libraries } from '../../libraries/typed/library-types.mts';
import { validatorNamed } from '../../libraries/library-tables.mts';
import { validatorsOf } from '../../libraries/project-libraries.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import type { RuleHint } from '../hint-types.mts';

function validatorForm(name: string) {
  return `${name} (\`${validatorNamed(name).call}\`)`;
}

function boundaryAdvice(libraries: Libraries) {
  const [validator = ''] = validatorsOf(libraries);
  return `Parse untrusted input once at the boundary with ${validatorForm(validator)} in an \`adapters/\` package, not with \`isinstance\` checks or a \`TypeGuard\`.`;
}

function importBoundaryAdvice(libraries: Libraries) {
  const validators = validatorsOf(libraries);
  return `Use ${validators.join(' or ')} only in an \`adapters/\` package to parse untrusted input (\`${validatorNamed(validators[0] ?? '').call}\`), and pass frozen dataclasses on from there.`;
}

const CAST_CONTAINER = /^cast\((?:list|dict|set|frozenset|tuple)\b|^cast\([^)]*\[/u;

function castBoundaryAdvice(subject: string, libraries: Libraries) {
  if (!CAST_CONTAINER.test(subject)) {
    return '';
  }
  const [validator = ''] = validatorsOf(libraries);
  return ` Parse untrusted input once in \`adapters/\` with ${validatorForm(validator)}.`;
}

export const TYPING_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [TYPE_CAST],
    describe: (subject) =>
      `\`${subject.split(' in ')[0] ?? ''}\` asserts a type without checking the value`,
    allowed: (subject, libraries) =>
      `Narrow the value with \`isinstance\` or \`match\`, or give it the correct type at its source.${castBoundaryAdvice(subject, libraries)}`,
  },
  {
    tool: RULES_TOOL,
    rules: [EXPLICIT_ANY],
    describe: (subject) => `\`${subject}\` is typed with an explicit \`Any\``,
    allowed:
      'Write the concrete type, a `Protocol`, a `TypeVar`, a `ParamSpec` or `object` (`dict[str, object]`, `Callable[..., object]`).',
  },
  {
    tool: RULES_TOOL,
    rules: [PYDANTIC_BOUNDARY],
    describe: (subject) => `${subject} is imported outside an adapters/ package`,
    allowed: (_subject, libraries) => importBoundaryAdvice(libraries),
  },
  {
    tool: RULES_TOOL,
    rules: [NO_TYPE_CHECK],
    describe: (subject) => `\`${subject}\` is excluded from type checking by \`@no_type_check\``,
    allowed: 'Remove the decorator and annotate the code so the checker can verify it.',
  },
  {
    tool: RULES_TOOL,
    rules: [NOT_TYPE_CHECKING],
    describe: (subject) => `\`${subject}\` hides code from the type checkers`,
    allowed:
      'Put the code in the normal flow; `if TYPE_CHECKING:` is only for imports that annotations need.',
  },
  {
    tool: RULES_TOOL,
    rules: [STUB_BESIDE_SOURCE],
    describe: (subject) => `\`${subject}\` sits beside its source and replaces it for the checkers`,
    allowed: 'Delete the `.pyi` file and annotate the `.py` file itself.',
  },
  {
    tool: RULES_TOOL,
    rules: [HANDWRITTEN_BOUNDARY_GUARD],
    describe: (subject) => `\`${subject}\` checks untrusted data by hand`,
    allowed: (_subject, libraries) => boundaryAdvice(libraries),
  },
  {
    tool: RULES_TOOL,
    rules: [ANY_IN_DOMAIN],
    describe: (subject) => `\`${subject}\` uses \`Any\` in domain code`,
    allowed:
      'Use the real type, a `Protocol`, a `TypeVar` or a frozen dataclass; parse untrusted data at the boundary so the domain only sees typed values.',
  },
  {
    tool: RULES_TOOL,
    rules: [PYDANTIC_ANY_FIELD],
    describe: (subject) => `The pydantic field \`${subject}\` is typed \`Any\``,
    allowed:
      'Give the field its real type (`str`, `int`, a nested model, `Literal[...]`) or constrain it with `Field(min_length=1)` so the model validates it.',
  },
  {
    tool: RULES_TOOL,
    rules: [PYDANTIC_EXTRA_ALLOW],
    describe: (subject) => `The pydantic model \`${subject}\` accepts unknown fields`,
    allowed:
      'Set `model_config = ConfigDict(extra="forbid")` (or leave the default `ignore`) and declare every field the model needs.',
  },
];
