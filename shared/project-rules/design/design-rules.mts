import type { LanguageColumns, RuleEntry, RuleKeys } from '../typed/rule-types.mts';

export const DESIGN_RULE_IDS = {
  mutableStateEscape: 'mutable-state-escape',
  contextThreading: 'context-threading',
  callerProtocol: 'caller-protocol',
  protocolContract: 'protocol-contract',
  forwardingChain: 'forwarding-chain',
  disjointConsumerGroups: 'disjoint-consumer-groups',
  dataClump: 'data-clump',
  repeatedPolicyDecision: 'repeated-policy-decision',
  foreignStateDecision: 'foreign-state-decision',
  shallowModule: 'shallow-module',
  refusedMember: 'refused-member',
  unusedResult: 'unused-result',
  repeatedCallerStep: 'repeated-caller-step',
  unreadResultField: 'unread-result-field',
  needlessParameter: 'needless-parameter',
  passThroughModule: 'pass-through-module',
};

export const MODEL_DESIGN_RULES: string[] = [
  DESIGN_RULE_IDS.shallowModule,
  DESIGN_RULE_IDS.unusedResult,
  DESIGN_RULE_IDS.needlessParameter,
  DESIGN_RULE_IDS.repeatedCallerStep,
  DESIGN_RULE_IDS.unreadResultField,
];

export const DESIGN_RULES: string[] = Object.values(DESIGN_RULE_IDS).filter(
  (rule) => !MODEL_DESIGN_RULES.includes(rule),
);

export const MODELLED_DESIGN_RULES: string[] = [...DESIGN_RULES, ...MODEL_DESIGN_RULES];

const ALL_DESIGN_RULES: string[] = Object.values(DESIGN_RULE_IDS);

const MODULES = 'modules';
const DESIGN_LISTS = [MODULES, 'types', 'callables'];
const MODEL_LISTS: Readonly<Record<string, readonly string[]>> = {
  [DESIGN_RULE_IDS.shallowModule]: [MODULES, 'depth'],
  [DESIGN_RULE_IDS.unusedResult]: [MODULES, 'unused'],
  [DESIGN_RULE_IDS.needlessParameter]: [MODULES, 'needless'],
  [DESIGN_RULE_IDS.repeatedCallerStep]: [MODULES, 'steps'],
  [DESIGN_RULE_IDS.unreadResultField]: [MODULES, 'unread'],
};

export const DESIGN_RULE_LISTS: Readonly<Record<string, readonly string[]>> = Object.fromEntries(
  ALL_DESIGN_RULES.map((rule) => [rule, MODEL_LISTS[rule] ?? DESIGN_LISTS]),
);

const GO_DESIGN_RULES = new Set<string>([
  DESIGN_RULE_IDS.mutableStateEscape,
  DESIGN_RULE_IDS.contextThreading,
  DESIGN_RULE_IDS.callerProtocol,
  DESIGN_RULE_IDS.protocolContract,
  DESIGN_RULE_IDS.forwardingChain,
  DESIGN_RULE_IDS.disjointConsumerGroups,
  DESIGN_RULE_IDS.dataClump,
  DESIGN_RULE_IDS.repeatedPolicyDecision,
  DESIGN_RULE_IDS.foreignStateDecision,
]);

const PARTIAL = 'partial';

const MODEL_LANGUAGES: LanguageColumns = {
  typescript: true,
  javascript: PARTIAL,
  java: true,
  python: false,
  kotlin: false,
  go: false,
  rust: true,
};

const TYPESCRIPT_AND_JAVA: LanguageColumns = {
  typescript: true,
  javascript: PARTIAL,
  java: true,
  python: false,
  kotlin: false,
  go: false,
  rust: false,
};

const RUST_DESIGN_RULES = new Set<string>([
  DESIGN_RULE_IDS.repeatedPolicyDecision,
  DESIGN_RULE_IDS.callerProtocol,
]);

const TYPESCRIPT_ONLY: LanguageColumns = { ...MODEL_LANGUAGES, java: false, rust: false };

const OWN_LANGUAGE_COLUMNS: Readonly<Record<string, LanguageColumns>> = {
  [DESIGN_RULE_IDS.shallowModule]: MODEL_LANGUAGES,
  [DESIGN_RULE_IDS.refusedMember]: TYPESCRIPT_AND_JAVA,
  [DESIGN_RULE_IDS.passThroughModule]: TYPESCRIPT_AND_JAVA,
  [DESIGN_RULE_IDS.unusedResult]: TYPESCRIPT_ONLY,
  [DESIGN_RULE_IDS.needlessParameter]: TYPESCRIPT_ONLY,
  [DESIGN_RULE_IDS.repeatedCallerStep]: TYPESCRIPT_ONLY,
  [DESIGN_RULE_IDS.unreadResultField]: TYPESCRIPT_ONLY,
};

export const DESIGN_RULE_LANGUAGES: Readonly<Record<string, LanguageColumns>> = Object.fromEntries(
  ALL_DESIGN_RULES.map((rule) => [
    rule,
    OWN_LANGUAGE_COLUMNS[rule] ?? {
      typescript: true,
      javascript: PARTIAL,
      java: true,
      python: true,
      kotlin: true,
      go: GO_DESIGN_RULES.has(rule),
      rust: RUST_DESIGN_RULES.has(rule),
    },
  ]),
);

export function designRulesOf(language: 'kotlin' | 'python'): string[] {
  return DESIGN_RULES.filter((rule) => DESIGN_RULE_LANGUAGES[rule]?.[language] === true);
}

export const DESIGN_RULE_SETTINGS: Readonly<Record<string, readonly string[]>> = {
  [DESIGN_RULE_IDS.protocolContract]: ['protocols'],
};

const FAILING_DESIGN_RULES = new Set<string>([
  DESIGN_RULE_IDS.mutableStateEscape,
  DESIGN_RULE_IDS.protocolContract,
  DESIGN_RULE_IDS.unreadResultField,
  DESIGN_RULE_IDS.needlessParameter,
]);

export const REPORT_ONLY_DESIGN_RULES: string[] = ALL_DESIGN_RULES.filter(
  (rule) => !FAILING_DESIGN_RULES.has(rule),
);

const LIMITS: RuleKeys<typeof DESIGN_RULE_IDS> = {
  mutableStateEscape:
    'a caller in another module changes (push, add, put, an element assignment...) the value an exported member returned, and that value is a private mutable field of the owner of that member; return a copy or add the operation to the owner',
  contextThreading:
    'report-only: a parameter of a project type with 5 or more fields passed whole through 2 or more callables, one in another module, that together read one field of it',
  callerProtocol:
    'report-only: the same 3 or more steps on one value of a project class repeated by 3 or more callables in 2 or more modules; outside Rust a step is a call whose result nothing uses, of a method not named `set...`, and the steps are statements that directly follow each other; on Rust a step is a method that changes or consumes the value, and the steps are statements of one block that directly follow each other, with nothing between them that uses the value or may leave the block (a step that is optional in one caller may lie between)',
  protocolContract:
    'a call that breaks a lifecycle the project lists in `protocols`: an `open` member without a `close` member on every exit, or a listed step before `open`',
  forwardingChain:
    'report-only: 2 or more forwarding hops in a row, each into another module, that pass the same parameters in order and return the result unchanged, with the same parameter and return types',
  disjointConsumerGroups:
    'report-only: the exported members of one class, used from other modules, split into 2 or more groups of 2 or more members that no caller module uses together, that share no field or helper, that each use a field and that each have 2 or more members calling other project code',
  dataClump:
    'report-only: the same 3 or more typed parameters (names and types) in 3 or more exported functions of 2 or more modules',
  repeatedPolicyDecision:
    'report-only: two decisions in different modules over the same enum or field that group its constants the same way, with an arm covering 2 or more constants, at least two of them asking a yes or no question',
  foreignStateDecision:
    'report-only: 2 or more functions outside a class with behaviour that branch on the same 2 or more of its fields',
  shallowModule:
    'report-only: a package (in Rust, a module) whose exported interface (4 or more members, a cost of 12 or more counting each parameter) has under 2 statements of implementation behind each unit of cost, with 4 or more method, function and constructor bodies of which half are one statement or less and 3 in 10 hand their parameters on unchanged',
  refusedMember:
    'report-only: a member of a project interface that 2 or more production implementations answer only by throwing that it is not supported',
  unusedResult:
    'report-only: a function that builds a value none of its callers reads, judged only when every caller is known',
  repeatedCallerStep:
    'report-only: a function whose 3 or more callers, in 2 or more files, all do the same one thing to its result (the same fallback constant, or the same call into a function that mostly serves it), judged only when every caller is known',
  unreadResultField:
    'a field of the object a function returns that none of its callers reads, judged only when every caller is known',
  needlessParameter:
    'a parameter that no caller chooses (never passed, or one constant the body branches on), judged only when every caller is known',
  passThroughModule:
    'report-only: a class or module whose 3 or more public functions each pass their parameters unchanged to one and the same project collaborator and return its result, when it shows the whole surface of the collaborator or a caller already goes around it; classes with a supertype, a framework annotation or decorator, or wiring of their own are left alone',
};

export function designRules(ids: RuleKeys<typeof DESIGN_RULE_IDS>): RuleEntry[] {
  return Object.entries(LIMITS).map(([key, limit]) => {
    const id = String(Reflect.get(ids, key));
    return {
      id,
      check: 'structure',
      limit,
      ...(FAILING_DESIGN_RULES.has(id) ? {} : { reportOnly: true as const }),
    };
  });
}
