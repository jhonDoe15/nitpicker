import { PRESET_IDS, type PresetId } from '../../languages/presets.mts';
import type { LanguageColumns, RuleEntry, RuleKeys } from '../typed/rule-types.mts';

export const STATED_RULE_IDS = {
  repeatedFormat: 'repeated-format',
  restatedList: 'restated-list',
  secondLibrary: 'second-library',
  helperCopy: 'helper-copy',
  restatedSchema: 'restated-schema',
  repeatedCondition: 'repeated-condition',
  conflictingDefault: 'conflicting-default',
  libraryCopy: 'library-copy',
  repeatedConversion: 'repeated-conversion',
  repeatedHookLogic: 'repeated-hook-logic',
  repeatedBlock: 'repeated-block',
  unreadSetting: 'unread-setting',
};

type StatedRule = { readonly limit: string; readonly languages: readonly PresetId[] };

const SCRIPTS: readonly PresetId[] = ['typescript', 'javascript'];
const SCRIPT_JAVA_AND_RUST: readonly PresetId[] = [...SCRIPTS, 'java', 'rust'];
const TYPESCRIPT_ONLY: readonly PresetId[] = ['typescript'];
const JAVA: readonly PresetId[] = ['java'];

const RULES: Readonly<Record<keyof typeof STATED_RULE_IDS, StatedRule>> = {
  repeatedFormat: {
    limit:
      'report-only: one regex with the same pattern and flags written in two or more production files of one package (the nearest folder with a `package.json`, `pom.xml`, Gradle build file or `Cargo.toml`): a regex literal or `new RegExp` of strings, Java `Pattern.compile`, `Pattern.matches`, the `String` methods `matches`, `replaceAll`, `replaceFirst` and `split` and the `regexp` of `@Pattern`, and Rust `Regex::new` of a string; a pattern under 12 characters, with fewer than 4 characters of its own, or that is one plain word with anchors states no format and is left out',
    languages: SCRIPT_JAVA_AND_RUST,
  },
  restatedList: {
    limit:
      'report-only: a TypeScript union of 3 or more strings that equals a constant array, `Set` or string enum, or a Java `List.of`, `Set.of`, `Arrays.asList` or array of 3 or more strings that equals the constants of an enum, when both are in one file or one file imports the other (Java: or both are in one folder)',
    languages: [...TYPESCRIPT_ONLY, ...JAVA],
  },
  secondLibrary: {
    limit:
      'report-only: a production file that imports a second library for a job (dates, HTTP requests, data validation, application state, logging, JSON, command line arguments) that another library of the same package already does in more files; a tie, type-only imports, files that import both, adapters, build scripts and configuration files, and a date library a picker of the package requires are left alone',
    languages: SCRIPT_JAVA_AND_RUST,
  },
  helperCopy: {
    limit:
      'report-only: a small function with the same body, parameter types and free names as one in another file, under another name or in another package, when it can call that one: in its own or an enclosing folder, in a package it depends on, or in a folder its own folder already imports from (and, unless that folder is a shared one, that does not import back); tests, fixtures, generated, decorated, overloaded and `use client` or `use server` functions, files that run code when imported, parameters without a type, `equals`, `hashCode` and `toString`, bodies with fewer than two operations or member reads or with no literal or outside name, and type guards that do not check a built-in type are left alone',
    languages: SCRIPTS,
  },
  restatedSchema: {
    limit:
      "report-only: a TypeScript interface or object type of two or more fields that writes out every field of a zod object schema of the same package, under the same name once a leading `Z`, `T` or `I` and a trailing `Schema`, `ZodSchema`, `Validator` or `Type` are left off, with each field's type and optionality equal to what the schema infers (under `exactOptionalPropertyTypes` an optional field must say `| undefined`); left alone are a schema with a field the engine cannot infer for certain (`transform`, `default`, `brand`, `unknown`, a `refine` that may narrow), an annotated or `.passthrough()` schema, a schema the type's file cannot import, a name the two files do not take from the same module, a generic, extending or merged type, a type in a declaration file or a script, a schema or type not declared at the top of its file and a type named in `z.ZodType<...>`",
    languages: TYPESCRIPT_ONLY,
  },
  repeatedCondition: {
    limit:
      'one `&&` or `||` condition written in two or more production Java files, when every operand asks the same receiver (a name, a field or `get` calls), whose type is declared once in the project, a boolean method without arguments or compares a field or getter of it with a constant of a project enum, and at least two different members are asked; order, parentheses and the negated form (`!a && !b` for `a || b`) count as the same; a parenthesised group under the other operator is read on its own; a longer chain of the same operator, calls on a type name, generated code and tests are left alone, and a method of the type that returns exactly that condition or its negation is named instead of reported; on Rust the operands may be any fields or argument-free method calls on a struct or enum of the project, or a comparison of one with a literal or a constant, a method that changes the value is left alone, and so are `examples` folders',
    languages: [...JAVA, 'rust'],
  },
  repeatedConversion: {
    limit:
      'report-only: production Java that builds a project type from another by constructor, builder or setters, writing exactly the values a converter writes, each the same way, where a converter is a method with one parameter whose body only builds and returns the result and reads at least three of its values from the parameter through fields and getters; the converter is in the same module and source set, or is a public method of one of the two types; extra or different values, generic types, converters that override a method, generated code and tests are left alone',
    languages: JAVA,
  },
  repeatedHookLogic: {
    limit:
      'report-only: state, refs, handlers and effects of a top-level React component or custom hook that are linked by data flow and written again in the same package, in a file that imports React or Preact hooks: equal token for token once their own names are set aside, in any order of the statements other than effects, while props and other values from the component may differ; a group has 30 tokens or more, state or a ref, and an effect or a handler of two or more statements (not only calls of its own setters) or a `try`; left alone are a group that renders JSX, writes anything outside itself, needs a value computed from its own state or declared after an early return, has effects with another effect or hook call between them or uses a name declared at the top of one of the files, a group split across packages, and tests and stories',
    languages: SCRIPTS,
  },
  repeatedBlock: {
    limit:
      'report-only: one to four whole statements inside a function, of 28 tokens or more, with the same tokens in three or more production files of one package, when they hold logic of their own (an operator, a condition, a loop, a template with a value, an index, a `try`; in Java also a lambda, in TypeScript and JavaScript also three calls or functions) and fit one function: at most one result, no `return` on one way only, no `break`, `continue` or `yield` of the code around them, and statements that belong together; silent for a block that starts or ends with setup (a declaration that only calls a hook or reads a name, a log call, an `if` that checks a log level, a guard that only leaves, a last `return` of names), that only passes values on, that names something with another import, another written type (Java) or a declaration of its own in each file, that uses `this` or `super`, in TypeScript and JavaScript also `arguments`, `__dirname`, `__filename`, `import.meta` or a relative `import()` or `require()`, that is one element, that stands in a copy `duplicate-clone` reports or where `repeated-hook-logic` reports it, for `equals`, `hashCode` and `toString`, and for tests, stories, examples, migrations, generated and minified files',
    languages: [...SCRIPTS, ...JAVA],
  },
  conflictingDefault: {
    limit:
      'report-only: one Spring property, system property or environment variable that the production files of one module (the folder above `src/main`, else the nearest folder with a `pom.xml` or Gradle build file) read with two different literal defaults: the default of an `@Value` placeholder, `System.getProperty`, `System.getenv().getOrDefault` and `getProperty` of a Spring `Environment`; numbers, booleans, durations, sizes, names and lists written in two ways are one default; empty and computed defaults, `@Profile` types, two reads that are both under an `@Conditional` annotation and example folders are left alone; a configuration file that sets the key makes the defaults unused, and the finding does not look for one',
    languages: JAVA,
  },
  libraryCopy: {
    limit:
      'report-only: a function whose body gives the same results as a library function that a production file of the package already imports: in TypeScript, `escapeRegExp`, `escape` and `chunk` of lodash (4 or later, 4.17 for `escape`), `es-toolkit` (1.20 or later for the first two) or their single-function packages, declared in the `dependencies`, `optionalDependencies` or (unless optional) `peerDependencies` of the nearest `package.json`; in Java, a private `boolean` method of one `String`, with a fitting word such as `blank`, `empty` or `text` in its name, that does what `isBlank`, `isNotBlank`, `isEmpty` or `isNotEmpty` of the commons-lang 3 `StringUtils` or `hasText` or `hasLength` of the Spring one does; only bodies equal to one of a fixed list are found, every parameter needs the written type `string`, `String`, `number` or an array, a method must be private, and a chunk function must be called only in its own file, with sizes that are whole numbers of at least 1; tests and generated code are left alone',
    languages: [...TYPESCRIPT_ONLY, ...JAVA],
  },
  unreadSetting: {
    limit:
      'report-only: a setting that is declared and bound, and that nothing reads. Java: a field of a Spring `@ConfigurationProperties` type, over a build of every module; silent when a module could not be read, for a public type of a published module, when the object or a list of its items is handed on whole, when another type binds the same key and reads it, and when a placeholder, SpEL expression or condition names the key; a read in a test does not count. TypeScript and JavaScript: an environment variable (capitals, digits and `_`, four characters or more) that a zod object parsed from `process.env`, or a `createEnv` call, lists in the same file, over the whole repository; any mention in code, tests, scripts, patches and components is a read, and so is an expansion such as `$KEY` in a configuration file, while documentation, type declarations and configuration lines that only set the variable are not; silent when the parsed object or the schema is listed, spread, serialised or handed to code outside the repository, when code builds the name while it runs, when the name starts with the name of a dependency or of the platform, when it is marked deprecated, when the package publishes the schema and in a repository with a git submodule that is not checked out',
    languages: [...SCRIPTS, ...JAVA],
  },
};

export const FAILING_STATED_RULES: readonly string[] = [STATED_RULE_IDS.repeatedCondition];

function columnsOf(languages: readonly PresetId[]): LanguageColumns {
  return Object.fromEntries(PRESET_IDS.map((id) => [id, languages.includes(id)]));
}

export function statedRules(ids: RuleKeys<typeof STATED_RULE_IDS>): RuleEntry[] {
  return Object.entries(RULES).map(([key, { limit, languages }]) => {
    const id = String(Reflect.get(ids, key));
    return {
      id,
      check: 'structure',
      limit,
      enforcedBy: columnsOf(languages),
      ...(FAILING_STATED_RULES.includes(id) ? {} : { reportOnly: true as const }),
    };
  });
}
