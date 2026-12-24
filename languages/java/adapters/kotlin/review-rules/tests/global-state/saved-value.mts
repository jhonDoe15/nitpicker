import type { TestScanned } from '../typed/discovery-types.mts';
import type { Access } from '../typed/rule-types.mts';
import { groupOf } from '../typed/indexing.mts';
import { closeOf, escapeRegExp } from '../discovery/text-scan.mts';
import { familyOf, memberFamily, stateChanges } from './state-changes.mts';
import { functionAround } from './state-restores.mts';

const SAVED_ARGUMENT = /(?:^|,)\s*([a-z_]\w*)(?:\s*!!)?\s*$/u;
const PROPERTY_FAMILY = 'System.property';

function argumentsOf(scanned: TestScanned, { offset }: Access): string {
  const open = scanned.code.indexOf('(', offset);
  return open < 0 ? '' : scanned.source.slice(open + 1, closeOf(scanned, open));
}

function firstArgument(text: string): string {
  return text.split(',', 1).join('').trim();
}

function savedRead(name: string): RegExp {
  return new RegExp(
    [
      String.raw`(?<![\w.])val\s+${escapeRegExp(name)}\b[^=\n]*=\s*`,
      String.raw`(?:java\.\w+\.)?([A-Z]\w*)\.(?:get([A-Z]\w*)?\s*\(([^()\n]*)\)|\x60?([a-z]\w*)\x60?)`,
    ].join(''),
    'u',
  );
}

export function putsBackSaved(scanned: TestScanned, change: Access): boolean {
  const body = functionAround(scanned, change.offset)?.body;
  const written = argumentsOf(scanned, change);
  const value = SAVED_ARGUMENT.exec(written)?.[1];
  if (body === undefined || value === undefined) {
    return false;
  }
  const saved = savedRead(value).exec(scanned.source.slice(body.start, change.offset));
  if (saved === null) {
    return false;
  }
  const [, , getter, key = '', member = ''] = saved;
  const type = groupOf(saved, 1);
  const read = getter === undefined ? member : `set${getter}`;
  const family = familyOf(change);
  if (`${type}.${memberFamily(type, read)}` !== family) {
    return false;
  }
  function sameKey(passed: string): boolean {
    return family !== PROPERTY_FAMILY || firstArgument(passed) === firstArgument(key);
  }
  return (
    sameKey(written) &&
    stateChanges(scanned).some(
      (redirect) =>
        redirect.offset > body.start + saved.index &&
        redirect.offset < change.offset &&
        familyOf(redirect) === family &&
        sameKey(argumentsOf(scanned, redirect)),
    )
  );
}
