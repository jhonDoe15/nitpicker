import type { EngineFinding } from '../../../../../../../shared/engine/engine-rows.mts';
import { withHintText } from '../../../../../preset/eslint-config/rule-hints.mts';
import type {
  ReplayDecoration,
  ReplayHolds,
} from '../../../../../preset/eslint-plugin/replay/decorations/replay-decoration.mts';
import type { NodeReplay } from '../node-replay.mts';
import type { ReplayDecorations } from './replayed-rules.mts';

type Conditions = EngineFinding['conditions'];

const REACT_19 = 'react-major-at-least';

function reactHolds(holds: ReplayHolds, conditions: Conditions): boolean {
  const react19 = holds === 'react-19';
  return (conditions ?? []).every(
    ([kind, value]) => kind === REACT_19 && value === '19' && react19,
  );
}

function holds(
  replay: NodeReplay,
  {
    finding,
    decoration,
    filename,
  }: {
    readonly finding: EngineFinding;
    readonly decoration: ReplayDecoration | undefined;
    readonly filename: string;
  },
): boolean {
  return decoration === undefined || decoration.holds === 'no-conditions'
    ? replay.conditionsHold(finding.rule, finding.conditions, filename)
    : reactHolds(decoration.holds, finding.conditions);
}

/**
 * The engine rows of the rules Node replays for one file, kept and worded as the wrapped JavaScript module would
 * report them: rows whose conditions the module would not hold are dropped, and each message gets the module's
 * hints appended in order.
 */
export function decoratedRows(
  replay: NodeReplay,
  {
    rows,
    rules,
    decorations,
    filename,
  }: {
    readonly rows: readonly EngineFinding[];
    readonly rules: ReadonlySet<string>;
    readonly decorations: ReplayDecorations | undefined;
    readonly filename: string;
  },
): EngineFinding[] {
  return rows.flatMap((finding) => {
    const decoration = decorations?.[finding.rule];
    const kept = rules.has(finding.rule) && holds(replay, { finding, decoration, filename });
    if (!kept) {
      return [];
    }
    const suffixes = decoration?.suffixes ?? [];
    return [{ ...finding, message: suffixes.reduce(withHintText, finding.message) }];
  });
}
