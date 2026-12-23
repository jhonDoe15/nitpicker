import type { Member } from './members.mts';
import { MINIMUM_LINES, touched, type OutlinedWindow } from './windows.mts';

const FORWARDER = new RegExp(
  [
    String.raw`^(?:(?:public|protected|final|synchronized) )*(?:<[^(){}]*> )?`,
    String.raw`[\w.$<>\[\]?, ]+? (?<name>[\w$]+) ?\((?<parameters>[^()]*)\) ?`,
    String.raw`(?:throws [\w.$, ]+)?\{ ?(?:return )?(?:this ?\. ?)?(?<delegate>[\w$]+) ?\. ?`,
    String.raw`(?<called>[\w$]+) ?\((?<arguments>[\w$, ]*)\) ?; ?\}$`,
  ].join(''),
);
const GENERIC = /<[^<>]*>/g;
const OVERRIDE = /@Override\b/;
const SELF = new Set(['this', 'super']);

function parameterNames(parameters: string): string[] {
  let flat = parameters;
  while (flat.search(GENERIC) !== -1) {
    flat = flat.replace(GENERIC, '');
  }
  return flat
    .split(',')
    .map((parameter) => /[\w$]+(?=\s*(?:\[\s*\]\s*)*$)/.exec(parameter)?.[0] ?? '')
    .filter((name) => name !== '');
}

export function isForwarder({ kind, annotations, code }: Member): boolean {
  if (kind !== 'method' || !OVERRIDE.test(annotations)) {
    return false;
  }
  const found = FORWARDER.exec(code.replace(/\s+/g, ' ').trim())?.groups;
  if (found === undefined || found['name'] !== found['called']) {
    return false;
  }
  const names = parameterNames(found['parameters'] ?? '');
  const passed = (found['arguments'] ?? '')
    .split(',')
    .map((argument) => argument.trim())
    .filter((argument) => argument !== '');
  return (
    !SELF.has(found['delegate'] ?? '') &&
    !names.includes(found['delegate'] ?? '') &&
    names.length === passed.length &&
    names.every((name, index) => name === passed[index])
  );
}

export function isForwardingOnly(side: OutlinedWindow): boolean {
  const members = touched(side).filter((member) => member.kind !== 'header');
  const methods = members.filter((member) => member.kind !== 'field');
  const fieldLines = members
    .filter((member) => member.kind === 'field')
    .reduce((total, member) => total + member.end - member.start + 1, 0);
  return fieldLines < MINIMUM_LINES && methods.length > 0 && methods.every(isForwarder);
}
