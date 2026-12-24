import { existsSync, readFileSync } from 'node:fs';
import {
  fieldOf,
  listOf,
  optionalText,
  parseJson,
  textOf,
  textsOf,
} from '../../../../../shared/values/readers.mts';

const UNSETTLED = 'unsettled';

type Fact = { readonly verdict: string | undefined; readonly [field: string]: unknown };

function openBodies(report: string): ReadonlySet<string> | undefined {
  if (!existsSync(report)) {
    return undefined;
  }
  const index = parseJson(readFileSync(report, 'utf8'));
  const modules = listOf(fieldOf(index, 'modules'));
  const whole = modules.every((module) => optionalText(fieldOf(module, 'unknown')) === undefined);
  const open = fieldOf(index, 'openBodies');
  return whole && modules.length > 0 && Array.isArray(open) ? new Set(textsOf(open)) : undefined;
}

export function settledBodies<Covered extends Fact>(
  covered: readonly Covered[],
  report: unknown,
): readonly Covered[] {
  if (!covered.some(({ verdict }) => verdict === UNSETTLED)) {
    return covered;
  }
  const open = report === undefined ? undefined : openBodies(textOf(report));
  return covered.map((fact) => {
    if (fact.verdict !== UNSETTLED) {
      return fact;
    }
    const bodies = textsOf(fact['bodies']);
    const closed = bodies.every(
      (body) => open?.has(body) === false && !open.has(body.slice(0, body.indexOf('#'))),
    );
    return { ...fact, verdict: closed && bodies.length > 0 ? 'exempt' : 'owned' };
  });
}
