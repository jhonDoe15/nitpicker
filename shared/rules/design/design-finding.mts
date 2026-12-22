import { REPORT_ONLY_DESIGN_RULES } from '../../project-rules/design/design-rules.mts';
import { ruleFindingFactory } from '../finding-parts.mts';
import type { RuleContext } from '../facts/typed/fact-types.mts';
import type { DesignFinding } from './typed/design-types.mts';

export function designFindingFactory(context: RuleContext): DesignFinding {
  return ruleFindingFactory(context, (rule) => REPORT_ONLY_DESIGN_RULES.includes(rule));
}

export function quoted(names: readonly string[]): string {
  const items = names.map((name) => `\`${name}\``);
  if (items.length <= 2) {
    return items.join(' and ');
  }
  return `${items.slice(0, -1).join(', ')} and ${String(items.at(-1))}`;
}
