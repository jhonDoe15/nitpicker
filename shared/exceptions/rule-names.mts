import { isPresetId } from '../languages/presets.mts';
import { PRESET_TOOLS, toolsOf } from './rule-tools.mts';
import { exceptionEntryText, exceptionSentence } from '../messages/exception-sentence.mts';

export function normalizeFunctionName(name: string): string {
  let quoted = false;
  let end = name.length;
  for (const [index, character] of Array.from(name).entries()) {
    if (character === '`') {
      quoted = !quoted;
    } else if (character === '(' && !quoted) {
      end = index;
      break;
    }
  }
  const bare = name.slice(0, end).trim().replaceAll('::', '.');
  return bare === '' ? name : bare;
}

export function exceptionRoute({
  rule,
  path,
  function: functionName,
  name,
  key,
}: {
  readonly rule: string;
  readonly path?: unknown;
  readonly function?: string | undefined;
  readonly name?: string | undefined;
  readonly key?: string | undefined;
}): string | undefined {
  if (typeof path !== 'string') {
    return undefined;
  }
  return exceptionSentence(
    exceptionEntryText({
      rule,
      path,
      name,
      ...(functionName === undefined ? {} : { function: normalizeFunctionName(functionName) }),
    }),
    key,
  );
}

const FULL_NAME_PREFIXES: readonly string[] = ['custom', 'rust-rules'];

function splitPrinted(
  rule: string,
): { tool: string; rest: string; tools: readonly string[] } | undefined {
  const separator = rule.indexOf('/');
  const rest = separator === -1 ? undefined : rule.slice(separator + 1);
  const tools = rest === undefined ? undefined : toolsOf(rest);
  const tool = rule.slice(0, separator);
  return rest !== undefined && tools !== undefined && !FULL_NAME_PREFIXES.includes(tool)
    ? { tool, rest, tools }
    : undefined;
}

export function canonicalRule(rule: string): string {
  const printed = splitPrinted(rule);
  return printed?.tools.includes(printed.tool) === true ? printed.rest : rule;
}

export function isAddedRule(rule: string): boolean {
  return toolsOf(canonicalRule(rule)) !== undefined;
}

export function toolPrefixError(rule: string, preset: string | undefined): string | undefined {
  const printed = splitPrinted(rule);
  if (printed === undefined) {
    return undefined;
  }
  const presetTools = isPresetId(preset) ? PRESET_TOOLS[preset] : undefined;
  const valid = printed.tools.filter((tool) =>
    (presetTools ?? Object.values(PRESET_TOOLS).flat()).includes(tool),
  );
  if (valid.includes(printed.tool)) {
    return undefined;
  }
  const printedForms = valid.map((tool) => `${tool}/${printed.rest}`);
  const advice = printedForms.length === 0 ? '' : ` or as ${printedForms.join(' or ')}`;
  return `unknown tool prefix "${printed.tool}" for ${printed.rest}: use the rule bare${advice}`;
}
