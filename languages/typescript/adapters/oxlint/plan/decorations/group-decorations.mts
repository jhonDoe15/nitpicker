import { replayDecorationOf } from '../../../../preset/eslint-plugin/replay/decorations/replay-decoration.mts';
import { fieldsOf } from '../../../../../../shared/values/readers.mts';
import {
  isUnwrappedRule,
  type ReplayDecorations,
} from '../../run/replay/decorations/replayed-rules.mts';

type Definition = (ruleId: string) => unknown;
type Settings = { readonly rules: Readonly<Record<string, unknown>>; readonly settings?: unknown };

/** The replay decoration of each enabled wrapped rule of a config: what its module does to the engine's rows for
 * these options and settings. Rules Node replays as they are, and rules with no decoration, are left out. */
export function replayDecorationsOf(
  rules: Readonly<Record<string, unknown>>,
  { settings, definition }: { readonly settings: unknown; readonly definition: Definition },
): ReplayDecorations | undefined {
  const given = fieldsOf(settings);
  const entries = Object.entries(rules).flatMap(([ruleId, setting]) => {
    if (isUnwrappedRule(ruleId)) {
      return [];
    }
    const decoration = replayDecorationOf(definition(ruleId), {
      options: Array.isArray(setting) ? setting.slice(1) : [],
      settings: given,
    });
    return decoration === undefined ? [] : [[ruleId, decoration] as const];
  });
  return entries.length === 0 ? undefined : Object.fromEntries(entries);
}

/** A group's settings with the replay decorations of its wrapped rules, when it has any. */
export function withReplayDecorations<Group extends Settings>(
  group: Group,
  definition: Definition,
): Group & { readonly replayDecorations?: ReplayDecorations } {
  const replayDecorations = replayDecorationsOf(group.rules, {
    settings: group.settings,
    definition,
  });
  return replayDecorations === undefined ? group : { ...group, replayDecorations };
}
