import {
  SIZE_HELD_MESSAGES,
  sizeGrewMessages,
  sizeMessages,
} from '../project-rules/size-rules.mts';
import { sourceRuleMessages } from '../project-rules/source-rules.mts';
import { textOf } from '../values/readers.mts';
import { exceptionSentence } from './exception-sentence.mts';

export type MessageValues = Readonly<Record<string, string | number | undefined>>;

const FIX_PLACEHOLDER = '{fix}';

export const EXCEPTION_HINT = exceptionSentence('{exception}');

const ALLOWED_OPEN = '\u27E6';
const ALLOWED_CLOSE = '\u27E7';
const ALLOWED_SPAN = /\u27E6([^\u27E7]*)\u27E7/gu;

export function listNames(names: readonly string[]): string {
  return names.length > 1
    ? `${names.slice(0, -1).join(', ')} and ${names.slice(-1).join('')}`
    : names.join('');
}

export function allowedForm(text: string): string {
  return `${ALLOWED_OPEN}${text}${ALLOWED_CLOSE}`;
}

export const NESTING_FIX =
  'Return early instead of nesting; where the deepest level already does, move the inner loop or callback into a named function, or flatten the lists first.';

export const UNUSED_OPTION_FIX = 'Remove it, or set it from a real call ({scope}).';

export const UNUSED_OPTION_TEXT = `Option {name} is never set. ${allowedForm(UNUSED_OPTION_FIX)}`;

const SHARED_IMPORTS_FEATURE_FORM =
  'Move what it needs into a shared root, pass it in from the composition root, or move {importer} into {feature}.';

export const BASE_MESSAGES = {
  functionStructure: '{name} has {value} {metric}; limit is {limit}',
  functionStatements: `{name} has {value} statements; limit is {limit}. ${allowedForm('Split by responsibility and name each part for what it checks or does.')}`,
  functionControlNesting: `{name} nests control flow {value} deep (limit {limit}). ${allowedForm(NESTING_FIX)}`,
  functionComplexity: `{name} has cyclomatic complexity {value}; limit is {limit}. ${allowedForm('Move each group of branches into a function named for the decision it makes, or replace a branch chain with a lookup.')}`,
  crapScoreLimit: `{name} has CRAP {crap}; score must be below {limit}. ${allowedForm('Test its uncovered branches, or split a branchy part into its own function.')}`,
  crapScoreLimitCovered: `{name} has CRAP {crap} although tests cover it; score must be below {limit}. ${allowedForm('Reduce its branches: split a branchy part into its own function.')}`,
  crapCoverageUnknown: `{name} has unknown coverage and no CRAP score: no test runs it. ${allowedForm('Add a test that calls it; for inline composition-root wiring, move it to a named function in adapters/ and test that.')}`,
  crapCoverageUnknownJava: `{name} has unknown coverage and no CRAP score: JaCoCo has no data for it, so no test runs it or it is annotated @Generated. ${allowedForm('Add a test that calls it, and remove @Generated from hand-written code.')}`,
  crapCoverageUnknownPlain: `{name} has unknown coverage and no CRAP score: no test runs it. ${allowedForm('Add a test that calls it.')}`,
  changedBranchCoverage: 'Branch coverage is {percent}%; minimum is {minimum}%',
  unusedProp: `Prop {name} is never passed. ${allowedForm('Remove it, or pass it from a real caller ({scope}).')} ${EXCEPTION_HINT}`,
  unreadProp: `No code in \`{component}\` reads the prop \`{prop}\`, but callers pass it. ${allowedForm('Remove it from the props type and from the callers, or use it.')} ${EXCEPTION_HINT}`,
  unusedOption: `${UNUSED_OPTION_TEXT} ${EXCEPTION_HINT}`,
  testOnlyExport: `Export {name} is only imported by tests. ${allowedForm('Remove `export`, or import it from production code.')} ${EXCEPTION_HINT}`,
  testOnlyReexport: `Export {name} is only imported by tests, and {reexporter} re-exports it, which is not a use. ${allowedForm('Remove the re-export and `export`, or import it from production code. If a host or tool loads {reexporter} instead of importing it, list it in "layout.entryPoints".')} ${EXCEPTION_HINT}`,
  testOnlyModule: `Module {name} is only imported by tests. ${allowedForm('Move it to a test-support/ folder, or import it from production code.')} ${EXCEPTION_HINT}`,
  testOnlyDeclaration: `{name} is only used by tests. ${allowedForm('Make it private to its module, or use it from production code.')} ${EXCEPTION_HINT}`,
  testOnlyFile: `Module {name} is only used by tests. ${allowedForm('Move it beside the tests as a test helper, or use it from production code.')} ${EXCEPTION_HINT}`,
  restatingDocComment: `This doc comment only restates {name}. ${allowedForm('Delete it, or say what the name cannot: a unit, a limit, an edge case or why.')} ${EXCEPTION_HINT}`,
  longDocComment: `This doc comment's description is {lines} lines (limit {limit}). ${allowedForm('Keep the non-obvious point, a unit, a limit or an edge case, and put the rest in names and types.')} ${EXCEPTION_HINT}`,
  slowTest: `{name} took {seconds} s; {kind} test may take {limit} s. ${allowedForm('{fix}.')} ${EXCEPTION_HINT}`,
  publicAlternativeBypass: `{names} is imported from {target}, around its public entry point {entry}. ${allowedForm('Import {publicNames} from {entry}.')} ${EXCEPTION_HINT}`,
  sharedUsedByOneFeature: `{path} is used only by feature {feature}. ${allowedForm('Move it into {directory}.')} ${EXCEPTION_HINT}`,
  featureInternalImport: `Import feature {feature} only through {face}: {importer} imports its internal module {target}. ${allowedForm('Expose what it needs there, or move the code both use to a shared root.')} ${EXCEPTION_HINT}`,
  sharedImportsFeature: `Shared code imports only shared code: {importer} is shared and imports feature {feature} ({targets}). ${allowedForm(SHARED_IMPORTS_FEATURE_FORM)} ${EXCEPTION_HINT}`,
  featureCycle: `Keep feature dependencies one-way: {importer} in {source} imports {feature} ({targets}), which depends back on {source} (cycle: {cycle}). ${allowedForm('Move what both need to a shared root, or invert this import behind an interface.')} ${EXCEPTION_HINT}`,
  foreignFeaturePersistence: `Use feature {feature} through its services, not its persistence: {importer} in feature {source} uses its {kind} {target}{via}. ${allowedForm("Call a service {feature} exposes on its public face, or keep a read model of your own fed by {feature}'s events or queries.")} ${EXCEPTION_HINT}`,
  duplicateDefinition: `{name} is also defined with {same} in {others}. ${allowedForm(FIX_PLACEHOLDER)} ${EXCEPTION_HINT}`,
  nearDuplicate: `{name} is a copy of {other} {difference}. ${allowedForm(FIX_PLACEHOLDER)} ${EXCEPTION_HINT}`,
  siblingCopyEdit: `{name} is edited here but not in {others}, where it has almost the same code. ${allowedForm('Edit it there too, or merge the copies.')} ${EXCEPTION_HINT}`,
  exportedNameCollision: `{name} is also exported by {others}; {importer} imports both. ${allowedForm(FIX_PLACEHOLDER)} ${EXCEPTION_HINT}`,
  redefinedLibraryComponent: `{name} is already rendered from {package} in {count}. ${allowedForm('Use that one.')} ${EXCEPTION_HINT}`,
  newIconAsset: `${allowedForm('Use an icon from {package} instead of adding {path}.')} ${EXCEPTION_HINT}`,
  stabilityDirectionFeature:
    "Keep feature dependencies pointing at more stable units: {source} (instability {sourceInstability}) depends on {target} (instability {targetInstability}). Depend on the other side's public face, or move the code that joins them into the composition root.",
  stabilityMovedBy: 'The change edited none of its files: it moved the numbers through {units}.',
  stabilityMovedElsewhere:
    'The change edited none of its files or of the files around it now, so the numbers moved through dependencies it removed or files it added elsewhere.',
  testConsoleOutput: `Tests print new console output: {output}. ${allowedForm('Fix the cause (for example a timer that outlives the test), or allow a third-party message in "testConsole.allow" of nitpicker.config.json.')} ${EXCEPTION_HINT}`,
};

function fill(text: string, values: MessageValues): string {
  return text.replaceAll(/\{(\w+)\}/g, (_: string, key: string) => String(values[key]));
}

export function renderMessage(template: unknown, values: MessageValues): string {
  return fill(textOf(template).replaceAll(ALLOWED_SPAN, '$1'), values);
}

function renderAllowedForm(template: string, values: MessageValues): string | undefined {
  const spans = [...template.matchAll(ALLOWED_SPAN)].map(([, text = '']) => fill(text, values));
  return spans.length === 0 ? undefined : spans.join(' ');
}

export function definedField(name: string, value: string | undefined): Record<string, string> {
  return value === undefined ? {} : { [name]: value };
}

export function allowedFormField(
  ...parts: readonly (string | undefined)[]
): Record<string, string> {
  const kept = parts.filter((part) => part !== undefined);
  return definedField('allowedForm', kept.length === 0 ? undefined : kept.join(' '));
}

export function messageFields(
  template: unknown,
  values: MessageValues,
): Record<string, string> & { message: string } {
  const text = textOf(template);
  return {
    message: renderMessage(text, values),
    ...allowedFormField(renderAllowedForm(text, values)),
  };
}

export const BASE_GREW_MESSAGES = {
  lines: `{name} grew from {base} to {value} lines (limit {limit}). ${allowedForm('Put new code in a new function.')}`,
  statements: `{name} grew from {base} to {value} statements (limit {limit}). ${allowedForm('Put new code in a new function.')}`,
  maxControlNesting: `{name} control nesting grew from {base} to {value} levels (limit {limit}). ${allowedForm('Put the new nested code in a new function.')}`,
  parameters: `{name} grew from {base} to {value} parameters (limit {limit}). ${allowedForm('Group related parameters into one object instead of adding another.')}`,
  complexity: `{name} complexity grew from {base} to {value} (limit {limit}). ${allowedForm('Put the new branches in a new function.')}`,
  crap: `{name} CRAP rose from {base} to {crap} (limit {limit}). ${allowedForm('Put new code in a new function and cover it with tests.')}`,
};

const BASE_HELD_MESSAGES = {
  lines:
    '{name}: {value} lines (limit {limit}), allowed because base was {base}; any increase fails.',
  statements:
    '{name}: {value} statements (limit {limit}), allowed because base was {base}; any increase fails.',
  maxControlNesting:
    '{name}: control nesting {value} (limit {limit}), allowed because base was {base}; any increase fails.',
  parameters:
    '{name}: {value} parameters (limit {limit}), allowed because base was {base}; any increase fails.',
  complexity:
    '{name}: complexity {value} (limit {limit}), allowed because base was {base}; any increase fails.',
  crap: '{name}: CRAP {crap} (limit {limit}), allowed because base was {base}; any increase fails.',
};

export const MESSAGES = {
  ...BASE_MESSAGES,
  ...sizeMessages(EXCEPTION_HINT, allowedForm),
  ...sourceRuleMessages(EXCEPTION_HINT, allowedForm),
};

export const GREW_MESSAGES = {
  ...BASE_GREW_MESSAGES,
  ...sizeGrewMessages(EXCEPTION_HINT, allowedForm),
};

export const HELD_MESSAGES = { ...BASE_HELD_MESSAGES, ...SIZE_HELD_MESSAGES };
