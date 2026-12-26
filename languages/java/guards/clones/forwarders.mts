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
const OVERRIDE = /@Override\b/;
const SELF = new Set(['this', 'super']);

function withoutTypeArguments(parameters: string): string {
  let depth = 0;
  let flat = '';
  for (const character of parameters) {
    depth += Number(character === '<') - Number(character === '>');
    flat += depth === 0 && character !== '>' ? character : '';
  }
  return flat;
}

function parameterNames(parameters: string): string[] {
  const flat = withoutTypeArguments(parameters);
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
  const names = parameterNames(String(found['parameters']));
  const passed = String(found['arguments'])
    .split(',')
    .map((argument) => argument.trim())
    .filter((argument) => argument !== '');
  const delegate = String(found['delegate']);
  return !SELF.has(delegate) && !names.includes(delegate) && names.join() === passed.join();
}

export function isForwardingOnly(side: OutlinedWindow): boolean {
  const members = touched(side).filter((member) => member.kind !== 'header');
  const methods = members.filter((member) => member.kind !== 'field');
  const fieldLines = members
    .filter((member) => member.kind === 'field')
    .reduce((total, member) => total + member.end - member.start + 1, 0);
  return fieldLines < MINIMUM_LINES && methods.length > 0 && methods.every(isForwarder);
}
