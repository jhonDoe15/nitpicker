import { readFileSync } from 'node:fs';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';

export function requestedOutputs(argumentList: readonly string[]): string[] {
  const request = parseJson(readFileSync(argumentList[1] ?? '', 'utf8'));
  return listOf(fieldOf(request, 'modules')).map((module) => textOf(fieldOf(module, 'output')));
}
