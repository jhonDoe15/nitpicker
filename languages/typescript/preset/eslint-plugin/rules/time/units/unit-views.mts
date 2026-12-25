import type { Unit } from '../../../../../../../shared/naming/time-units/unit-names.mts';
import { convertedUnit as scaledUnit } from '../../../../../../../shared/naming/time-units/unit-names.mts';

export type { Unit };

function isUnit(value: string | undefined): value is Unit {
  return value === 'ns' || value === 'us' || value === 'ms' || value === 's' || value === 'min';
}

export function convertedUnit(
  unit: Unit | undefined,
  factor: number,
  operator: string,
): Unit | undefined {
  const converted = scaledUnit(unit, factor, operator);
  return isUnit(converted) ? converted : undefined;
}
