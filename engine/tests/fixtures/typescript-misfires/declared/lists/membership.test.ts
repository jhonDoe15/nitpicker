import type { Ids, Listed, OtherIds, Wrapped } from './values';
import { NAMES, RENAMED, COPIED, DECLARED, TEXT, changing } from './values';
import { arrow, either, idsOf, inferred, later, laterInferred, linesOf } from './values';
import { again, endless, missing, namesOf, nothing, sometimes, steps, text, textsOf } from './values';
import fallback from './values';
import * as all from './values';
import { fromPackage } from 'some-package';

type Local = string[];

function localNames(): Local {
  return [];
}

export function lists(ids: Ids, wrapped: Wrapped, other: OtherIds, local: Local) {
  expect(ids).toContain('a');
  expect(wrapped).toContain('a');
  expect(other).toContain('a');
  expect(local).toContain('a');
  expect(NAMES).toContain('a');
  expect(RENAMED).toContain('a');
  expect(COPIED).toContain('a');
  expect(DECLARED).toContain('a');
}

export async function results(ready: boolean) {
  const kept = textsOf([]);
  expect(kept).toContain('a');
  expect(namesOf([])).toContain('a');
  expect(idsOf([])).toContain('a');
  expect(inferred(ready)).toContain('a');
  expect(arrow([])).toContain('a');
  expect(await later()).toContain('a');
  expect(await laterInferred()).toContain('a');
  expect(localNames()).toContain('a');
  expect(ready ? NAMES : idsOf([])).toContain('a');
  expect(idsOf([])!).toContain('a');
}

export function reported(listed: Listed, ready: boolean) {
  expect(listed).toContain('a');
  expect(listed.ids).toContain('a');
  expect(TEXT).toContain('a');
  expect(changing).toContain('a');
  expect(text()).toContain('a');
  expect(either(ready)).toContain('a');
  expect(sometimes(ready)).toContain('a');
  expect(nothing()).toContain('a');
  expect(linesOf('a')).toContain('a');
  expect(steps()).toContain('a');
  expect(later()).toContain('a');
  expect(laterInferred()).toContain('a');
  expect(endless()).toContain('a');
  expect(again()).toContain('a');
  expect(missing()).toContain('a');
  expect(fallback).toContain('a');
  expect(all.NAMES).toContain('a');
  expect(fromPackage).toContain('a');
}

export function shadowed<Ids>(ids: Ids, NAMES: string) {
  expect(ids).toContain('a');
  expect(NAMES).toContain('a');
}
