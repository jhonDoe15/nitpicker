import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { checkoutModulePath } from '../../paths/checkout-module.mts';
import { RULES } from '../../policy.mts';
import { PRESET_IDS } from '../../languages/presets.mts';
import { FACT_RULE_LANGUAGES, enforcementOf } from '../../project-rules/fact-rules.mts';
import { catalogFileOf, isKotlinPath, mentionsRule, ruleEmitters } from './rule-emitters.mts';

type Evidence = { readonly file: string; readonly evidence: RegExp };
type Documented = Readonly<Record<string, Readonly<Record<string, Evidence>>>>;
type Rule = (typeof RULES)[number];

const repositoryRoot = path.resolve(import.meta.dirname, '../../..');

const GO_REGISTERED_FACT_RULES_ONLY = {
  file: 'languages/go/adapters/facts/go-fact-findings.mts',
  evidence: /const registered = registeredFactRules\(LANGUAGE\)/u,
};
const GO_FACT_RULES_NOT_RUN = Object.fromEntries(
  ['exported-name-collision'].map((rule) => [rule, GO_REGISTERED_FACT_RULES_ONLY]),
);
const JVM_RUNTIME_EDGES_ONLY = {
  file: 'languages/java/adapters/test-runtime/test-graph.mts',
  evidence: /kind: EDGE_KINDS\.RUNTIME/u,
};
const TS_COMPLEXITY_IS_AN_ESLINT_RULE = {
  file: 'languages/typescript/preset/defaults/eslint.config.mts',
  evidence: /'nitpicker\/cognitive-complexity'/u,
};
const RUST_FILE_LIMITS_ONLY = {
  file: 'languages/rust/adapters/structure/rust-structure.mts',
  evidence: /const FILE_CHECKS = \['lineLength', 'folderFiles'\]/u,
};
const RUST_STRUCTURE_NOT_RUN = Object.fromEntries(
  [
    'folder-depth-limit',
    'class-methods-limit',
    'class-fields-limit',
    'inheritance-depth-limit',
  ].map((rule) => [rule, RUST_FILE_LIMITS_ONLY]),
);
const NO_UNION_OR_ENUM_READ = {
  file: 'engine/src/stated/trees.rs',
  evidence: /fn rust_node\(/u,
};
const UNIONS_ONLY_IN_TYPESCRIPT = {
  file: 'engine/src/stated/typescript.rs',
  evidence: /fn visit_ts_type_alias_declaration/u,
};
const SCHEMAS_READ_ONLY_IN_TYPESCRIPT = {
  file: 'engine/src/stated/typescript.rs',
  evidence: /super::shapes::read/u,
};
const HANDLERS_READ_ONLY_IN_TYPESCRIPT = {
  file: 'engine/src/typescript/request_rules/mod.rs',
  evidence: /const TYPED: \[&str; 3\] = \["ts", "mts", "cts"\]/u,
};
const REPEATS_READ_ONLY_IN_JAVA = {
  file: 'shared/engine-checks/stated-values/stated-values.mts',
  evidence: /file\.endsWith\('\.java'\)/u,
};
const HOOKS_READ_ONLY_IN_TYPESCRIPT = {
  file: 'engine/src/stated/typescript.rs',
  evidence: /super::hooks::read/u,
};
const KOTLIN_FILES_NOT_READ = {
  file: 'languages/java/adapters/reuse/jvm-reuse-facts.mts',
  evidence: /kotlin \? \[\] : facts\.modules/u,
};
const HELPERS_READ_ONLY_TYPESCRIPT = {
  file: 'shared/engine-checks/stated-values/stated-values.mts',
  evidence: /const HELPER_LANGUAGES = \[\['typescript',/u,
};
const SETTINGS_READ_ONLY_IN_SCRIPTS = {
  file: 'engine/src/stated/settings/mod.rs',
  evidence: /if !mentions::is_script\(file\)/u,
};
const DEFAULTS_READ_ONLY_JAVA = {
  file: 'engine/src/stated/mod.rs',
  evidence: /if !rust \{\s*defaults::java::read/u,
};

const LIBRARY_COPIES_NOT_READ_IN_RUST = {
  file: 'engine/src/stated/mod.rs',
  evidence: /if !rust \{\s*defaults::java::read[^}]*provided::java::read/u,
};

const LIBRARY_COPIES_NEED_WRITTEN_TYPES = {
  file: 'engine/src/stated/provided/script.rs',
  evidence: /parameter\.type_annotation\.as_ref\(\)\?/u,
};

const BLOCKS_NOT_READ_IN_RUST = {
  file: 'engine/src/stated/mod.rs',
  evidence: /Family::Rust => read_tree\(&path, &crate::rust::Rust, true, false,/u,
};

const JSON_TYPES_ONLY_IN_TYPESCRIPT = {
  file: 'shared/engine-checks/project-checks/script-checks.mts',
  evidence: /reads: TYPESCRIPT_FILE,/u,
};

const NOT_ENFORCED_ALTHOUGH_EMITTED: Documented = {
  rust: {
    ...RUST_STRUCTURE_NOT_RUN,
    'restated-list': NO_UNION_OR_ENUM_READ,
    'repeated-conversion': REPEATS_READ_ONLY_IN_JAVA,
    'restated-schema': SCHEMAS_READ_ONLY_IN_TYPESCRIPT,
    'repeated-hook-logic': HOOKS_READ_ONLY_IN_TYPESCRIPT,
    'repeated-block': BLOCKS_NOT_READ_IN_RUST,
    'helper-copy': HELPERS_READ_ONLY_TYPESCRIPT,
    'conflicting-default': DEFAULTS_READ_ONLY_JAVA,
    'unread-setting': SETTINGS_READ_ONLY_IN_SCRIPTS,
    'library-copy': LIBRARY_COPIES_NOT_READ_IN_RUST,
  },
  typescript: {
    'function-complexity-limit': TS_COMPLEXITY_IS_AN_ESLINT_RULE,
    'repeated-condition': REPEATS_READ_ONLY_IN_JAVA,
    'conflicting-default': DEFAULTS_READ_ONLY_JAVA,
    'repeated-conversion': REPEATS_READ_ONLY_IN_JAVA,
  },
  java: {
    'helper-copy': HELPERS_READ_ONLY_TYPESCRIPT,
    'restated-schema': SCHEMAS_READ_ONLY_IN_TYPESCRIPT,
    'repeated-hook-logic': HOOKS_READ_ONLY_IN_TYPESCRIPT,
    'type-only-production-dependency': JVM_RUNTIME_EDGES_ONLY,
  },
  kotlin: {
    'repeated-format': KOTLIN_FILES_NOT_READ,
    'restated-list': KOTLIN_FILES_NOT_READ,
    'restated-schema': KOTLIN_FILES_NOT_READ,
    'repeated-hook-logic': KOTLIN_FILES_NOT_READ,
    'repeated-block': KOTLIN_FILES_NOT_READ,
    'repeated-condition': KOTLIN_FILES_NOT_READ,
    'repeated-conversion': KOTLIN_FILES_NOT_READ,
    'second-library': KOTLIN_FILES_NOT_READ,
    'helper-copy': KOTLIN_FILES_NOT_READ,
    'conflicting-default': KOTLIN_FILES_NOT_READ,
    'unread-setting': KOTLIN_FILES_NOT_READ,
    'library-copy': KOTLIN_FILES_NOT_READ,
    'type-only-production-dependency': JVM_RUNTIME_EDGES_ONLY,
  },
  go: {
    ...GO_FACT_RULES_NOT_RUN,
    'type-only-production-dependency': {
      file: 'languages/go/adapters/test-runtime/go-test-runtime.mts',
      evidence: /kind: EDGE_KINDS\.RUNTIME/u,
    },
    'domain-imports-framework-context': {
      file: 'languages/go/adapters/domain/go-domain-libraries.mts',
      evidence: /const WHOLE_PACKAGE_RULES[^=]*= \[\n {2}\[RULE_IDS\.domainImportsClient/u,
    },
    'inheritance-depth-limit': {
      file: 'languages/go/catalog/go-config.mts',
      evidence: /Go has no inheritance/u,
    },
  },
  javascript: {
    'lossy-json-type': JSON_TYPES_ONLY_IN_TYPESCRIPT,
    'restated-list': UNIONS_ONLY_IN_TYPESCRIPT,
    'library-copy': LIBRARY_COPIES_NEED_WRITTEN_TYPES,
    'repeated-condition': REPEATS_READ_ONLY_IN_JAVA,
    'repeated-conversion': REPEATS_READ_ONLY_IN_JAVA,
    'restated-schema': SCHEMAS_READ_ONLY_IN_TYPESCRIPT,
    'skipped-request-validation': HANDLERS_READ_ONLY_IN_TYPESCRIPT,
    'conflicting-default': DEFAULTS_READ_ONLY_JAVA,
    'function-complexity-limit': TS_COMPLEXITY_IS_AN_ESLINT_RULE,
    'unused-prop': {
      file: 'languages/typescript/preset/unused-api/analyze.mts',
      evidence: /!layout\.javascript\s*&&\s*isReactProject/u,
    },
    'javascript-in-typescript-project': {
      file: 'languages/typescript/preset/structure/sources/javascript-files.mts',
      evidence: /isJavascriptPolicy/u,
    },
  },
};

const emitters = new Map(
  PRESET_IDS.map((language): [string, Map<string, string[]>] => [language, ruleEmitters(language)]),
);

function emittedBy(language: string, ruleId: string): string[] {
  return emitters.get(language)?.get(ruleId) ?? [];
}

const FACT_ENGINE: Evidence = {
  file: 'shared/rules/facts/evaluate.mts',
  evidence: /registeredFactRules/u,
};

function documented(language: string, ruleId: string): Evidence | undefined {
  return (
    NOT_ENFORCED_ALTHOUGH_EMITTED[language]?.[ruleId] ??
    (FACT_RULE_LANGUAGES[ruleId] === undefined ? undefined : FACT_ENGINE)
  );
}

function fixFor(id: string): string {
  return [
    `fix enforcedBy for ${id} in ${catalogFileOf(id)},`,
    'or add a NOT_ENFORCED_ALTHOUGH_EMITTED entry with evidence to this test',
  ].join(' ');
}

function disagreement(language: string, { id, enforcedBy }: Rule): string | undefined {
  const claimed = enforcementOf(enforcedBy, language) !== false;
  const found = emittedBy(language, id);
  if (claimed && found.length === 0) {
    const marked = String(enforcementOf(enforcedBy, language));
    return `${language}: ${id} is marked ${marked} but no adapter emits it; ${fixFor(id)}`;
  }
  if (!claimed && found.length > 0 && documented(language, id) === undefined) {
    return `${language}: ${id} is marked not enforced but ${found[0] ?? ''} emits it; ${fixFor(id)}`;
  }
  const kotlinOnly = language === 'kotlin' && claimed && enforcedBy['java'] === false;
  if (kotlinOnly && !found.some(isKotlinPath)) {
    return `kotlin: ${id} is marked enforced but only Java adapters emit it; ${fixFor(id)}`;
  }
  return undefined;
}

function disagreements(): (string | undefined)[] {
  return PRESET_IDS.flatMap((language) =>
    RULES.map((rule) => disagreement(language, rule)).filter((message) => message !== undefined),
  );
}

describe('the enforcedBy column of every catalogued rule', () => {
  it('names a language exactly when an adapter of that preset emits the rule', () => {
    expect(disagreements()).toEqual([]);
  });
  it('is emitted by at least one preset, whatever its column says', () => {
    const unused = RULES.filter(({ id }) =>
      PRESET_IDS.every((language) => emittedBy(language, id).length === 0),
    ).map(({ id }) => id);

    expect(unused).toEqual([]);
  });
  it('leaves fact rules to the registry the fact engine runs them by', () => {
    const { file, evidence } = FACT_ENGINE;

    expect(readFileSync(path.join(repositoryRoot, file), 'utf8')).toMatch(evidence);
  });
  it('keeps every documented exception tied to code that still holds it', () => {
    const documented = Object.entries(NOT_ENFORCED_ALTHOUGH_EMITTED).flatMap(([language, rules]) =>
      Object.entries(rules).map(([ruleId, { file, evidence }]) => ({
        name: `${language} ${ruleId}`,
        enforced: enforcementOf(RULES.find(({ id }) => id === ruleId)?.enforcedBy, language),
        emitted: emittedBy(language, ruleId).length > 0,
        evidenceHeld: evidence.test(
          readFileSync(checkoutModulePath(path.join(repositoryRoot, file)), 'utf8'),
        ),
      })),
    );
    expect(documented.map(({ name, enforced }) => [name, enforced])).toEqual(
      documented.map(({ name }) => [name, false]),
    );
    expect(documented.map(({ name, emitted }) => [name, emitted])).toEqual(
      documented.map(({ name }) => [name, true]),
    );
    expect(documented.map(({ name, evidenceHeld }) => [name, evidenceHeld])).toEqual(
      documented.map(({ name }) => [name, true]),
    );
  });
  it('finds the adapters that emit a rule in the language folders and the shared code they import, and counts only the rules a call of the shared fact evaluator lists', () => {
    const found = (language: string, ruleId: string, file: string): boolean =>
      emittedBy(language, ruleId).includes(file);

    expect([
      found(
        'python',
        'unused-dependency',
        'languages/python/adapters/dependencies/dependency-findings.mts',
      ),
      found(
        'typescript',
        'unused-dependency',
        'languages/typescript/adapters/quality-areas/reporting/dead-code.mts',
      ),
      found('python', 'class-methods-limit', 'shared/rules/size/class-limits.mts'),
      found('python', 'committed-env-file', 'shared/hygiene/files/repository-files.mts'),
    ]).toEqual([true, true, true, true]);
    expect(emittedBy('java', 'unused-option')).toEqual([]);
    expect([
      emittedBy('java', 'mutable-state-escape'),
      emittedBy('java', 'duplicate-definition'),
      found(
        'typescript',
        'duplicate-definition',
        'languages/typescript/preset/structure/reuse/reuse-findings.mts',
      ),
    ]).toEqual([
      ['languages/java/adapters/design/design-findings.mts'],
      ['languages/java/adapters/reuse/jvm-reuse-facts.mts'],
      true,
    ]);
    expect(emittedBy('kotlin', 'unused-option')).toEqual([
      'languages/java/adapters/kotlin/review-rules/main/forwarding/forwarding-wrappers.mts',
      'languages/java/adapters/kotlin/review-rules/main/unused-options/call-reach.mts',
      'languages/java/adapters/kotlin/review-rules/main/unused-options/unused-option-gaps.mts',
      'languages/java/adapters/kotlin/review-rules/main/unused-options/unused-option-sites.mts',
      'languages/java/adapters/kotlin/review-rules/main/unused-options/unused-option-units.mts',
      'languages/java/adapters/kotlin/review-rules/main/unused-options/unused-options.mts',
      'languages/java/adapters/kotlin/review-rules/review-findings.mts',
      'languages/java/adapters/kotlin/review-rules/typed/kotlin-fact-types.mts',
      'languages/java/adapters/kotlin/review-rules/typed/review-context-types.mts',
    ]);
  });
  it('does not count a rule named only in a comment', () => {
    const rule = 'unused-dependency';

    expect([
      mentionsRule(
        'a.mjs',
        `// ${rule}\n/* ${rule} */\nconst url = 'https://example.com';\n`,
        rule,
      ),
      mentionsRule('a.py', `# ${rule}\n`, rule),
      mentionsRule('a.mjs', `const url = 'https://example.com'; const id = '${rule}';\n`, rule),
      mentionsRule('a.py', `RULE = "${rule}"\n`, rule),
    ]).toEqual([false, false, true, true]);
  });
  it('names the catalog file to fix', () => {
    expect([catalogFileOf('unused-dependency'), catalogFileOf('unused-prop')]).toEqual([
      'shared/project-rules/hygiene-rules.mts',
      'shared/unused-api/unused-api-policy.mts',
    ]);
  });
});
