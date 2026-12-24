import { present } from '../../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import {
  isEpochName as untypedIsEpochName,
  unitOfCallName as untypedUnitOfCallName,
  unitOfConstant as untypedUnitOfConstant,
  unitOfName as untypedUnitOfName,
} from '../../../../../../../shared/naming/time-units/unit-names.mts';
import { checkCall, hasDurationProperty, reportArgument, reportNarrowed } from './unit-reports.mts';
import type { Parser, Selector, UnitBase, UnitValue } from './unit-shapes.mts';

const isEpochName: (name: string) => boolean = untypedIsEpochName;
const unitOfCallName: (name: string) => string | undefined = untypedUnitOfCallName;
const unitOfConstant: (name: string) => string | undefined = untypedUnitOfConstant;
const unitOfName: (name: string) => string | undefined = untypedUnitOfName;

const UNIT_TYPES = new Set(['TimeUnit', 'ChronoUnit', 'DurationUnit']);
const DURATION_PROPERTIES: ReadonlyMap<string, string> = new Map([
  ['nanoseconds', 'ns'],
  ['microseconds', 'us'],
  ['milliseconds', 'ms'],
  ['seconds', 's'],
  ['minutes', 'min'],
]);
const PASSING = new Set([
  'toLong',
  'toDouble',
  'toFloat',
  'absoluteValue',
  'coerceAtLeast',
  'coerceAtMost',
]);
const CALL_UNITS: ReadonlyMap<string, string> = new Map([
  ['nanoTime', 'ns'],
  ['measureNanoTime', 'ns'],
]);
const EPOCH_CALLS = new Set(['currentTimeMillis']);
const RECEIVER_CALLS: ReadonlyMap<string, string> = new Map([['Thread.sleep', 'ms']]);
const EPOCH_SELECTORS = new Set(['Date.time', 'Date.getTime']);

export function namedValue(name: string, unit: string | undefined, call = false): UnitValue {
  return unit === undefined
    ? { name }
    : { name, unit, epoch: isEpochName(name) || (call && EPOCH_CALLS.has(name)) || undefined };
}

export function callValue(name: string): UnitValue {
  return namedValue(name, CALL_UNITS.get(name) ?? unitOfCallName(name), true);
}

function unitTypeValue(receiver: UnitValue, name: string, call: boolean): UnitValue | undefined {
  const unit = call ? undefined : unitOfConstant(name);
  const type = receiver.name;
  return type !== undefined && UNIT_TYPES.has(type) && unit !== undefined
    ? { timeUnit: unit, name: `${type}.${name}` }
    : undefined;
}

function unitTypeCall(file: UnitBase, { receiver, name, nameIndex, args }: Selector): UnitValue {
  const first = args?.[0];
  if (first !== undefined && first.name === undefined) {
    reportArgument(file, {
      nameIndex,
      callee: `${present(receiver.name)}.${name}`,
      unit: receiver.timeUnit,
      value: first.value,
      parameter: 'duration',
    });
  }
  return callValue(name);
}

function durationProperty(file: UnitBase, { receiver, name, nameIndex }: Selector): UnitValue {
  const unit = DURATION_PROPERTIES.get(name);
  reportArgument(file, {
    nameIndex,
    callee: `.${name}`,
    unit,
    value: receiver,
    parameter: 'receiver',
  });
  return {};
}

function durationOf(file: UnitBase, { receiver, nameIndex }: Selector, unit: string): UnitValue {
  reportArgument(file, {
    nameIndex,
    callee: '.toDuration',
    unit,
    value: receiver,
    parameter: 'receiver',
  });
  return {};
}

function narrowed(file: UnitBase, narrowedAt: Parameters<typeof reportNarrowed>[1]): UnitValue {
  reportNarrowed(file, narrowedAt);
  return { unit: narrowedAt.value.unit, epoch: true };
}

function narrowing(
  file: UnitBase,
  { receiver, name, nameIndex, args }: Selector,
): UnitValue | undefined {
  if (args === undefined) {
    return undefined;
  }
  if (name === 'toInt' && receiver.epoch === true) {
    return narrowed(file, { index: nameIndex, value: receiver, operator: '.toInt()' });
  }
  const first = args[0]?.value;
  return name === 'toIntExact' && first?.epoch === true
    ? narrowed(file, { index: nameIndex, value: first, operator: 'Math.toIntExact' })
    : undefined;
}

function conversion(file: UnitBase, selector: Selector): UnitValue | undefined {
  const { receiver, name, args } = selector;
  const unit = args?.[0]?.value.timeUnit;
  if (name === 'toDuration' && unit !== undefined) {
    return durationOf(file, selector, unit);
  }
  const passed = PASSING.has(name) ? { unit: receiver.unit, epoch: receiver.epoch } : undefined;
  return narrowing(file, selector) ?? passed;
}

function plainSelector(file: UnitBase, selector: Selector): UnitValue {
  const { receiver, name, args } = selector;
  if (EPOCH_SELECTORS.has(`${receiver.name ?? ''}.${name}`)) {
    return { unit: 'ms', epoch: true };
  }
  if (args !== undefined) {
    const unit = RECEIVER_CALLS.get(`${receiver.name ?? ''}.${name}`);
    checkCall(file, { ...selector, args, unit });
    return callValue(name);
  }
  return namedValue(name, unitOfName(name));
}

function unitSelector(file: UnitBase, selector: Selector): UnitValue | undefined {
  const { receiver, name, args } = selector;
  const call = args !== undefined;
  const unitType = unitTypeValue(receiver, name, call);
  if (unitType !== undefined) {
    return unitType;
  }
  if (receiver.timeUnit !== undefined && call) {
    return unitTypeCall(file, selector);
  }
  return !call && DURATION_PROPERTIES.has(name) && hasDurationProperty(file, name)
    ? durationProperty(file, selector)
    : undefined;
}

export function selectorValue(parser: Parser, selector: Selector): UnitValue {
  const { file } = parser;
  return (
    unitSelector(file, selector) ?? conversion(file, selector) ?? plainSelector(file, selector)
  );
}
