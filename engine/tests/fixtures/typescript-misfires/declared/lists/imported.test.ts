import { DEEP, FIRST, GONE, NAMES, OWN, SHADOWED, TAKEN, TEXT, TITLE, TWICE, idsOf, inner, namesOf, taken } from './barrel';
import type { DeepIds, Ids } from './barrel';
import named, * as together from './default-name';
import list from './default-list';
import text from './default-text';
import names from './default-function';
import arrow from './default-arrow';
import anonymous from './default-anonymous';
import alias from './default-alias';
import { default as spelled } from './default-name';
import absent from './values';
import * as all from './values';
import * as barrel from './barrel';
import * as objects from './objects';
import * as library from 'some-package';
import config, { changing, checked, doubled, getter, known, spread, twice, typed } from './objects';

const local = { ids: ['a'], text: 'a' };

export function stars(deep: DeepIds, ids: Ids) {
  expect(NAMES).toContain('a');
  expect(DEEP).toContain('a');
  expect(OWN).toContain('a');
  expect(TITLE).toContain('a');
  expect(SHADOWED).toContain('a');
  expect(TWICE).toContain('a');
  expect(namesOf([])).toContain('a');
  expect(idsOf([])).toContain('a');
  expect(deep).toContain('a');
  expect(ids).toContain('a');
}

export function defaults() {
  expect(named).toContain('a');
  expect(list).toContain('a');
  expect(names()).toContain('a');
  expect(arrow()).toContain('a');
  expect(anonymous()).toContain('a');
  expect(alias).toContain('a');
  expect(spelled).toContain('a');
}

export function members(ids: all.Ids) {
  expect(all.NAMES).toContain('a');
  expect(ids).toContain('a');
  expect(all.idsOf([])).toContain('a');
  expect(barrel.DEEP).toContain('a');
  expect(together.default).toContain('a');
}

export function properties() {
  expect(known.ids).toContain('a');
  expect(known.read).toContain('a');
  expect(checked.ids).toContain('a');
  expect(config.ids).toContain('a');
  expect(objects.known.ids).toContain('a');
  expect(local.ids).toContain('a');
}

export function reported(name: string) {
  expect(TEXT).toContain('a');
  expect(inner.NAMES).toContain('a');
  expect(taken).toContain('a');
  expect(TAKEN).toContain('a');
  expect(FIRST).toContain('a');
  expect(GONE).toContain('a');
  expect(text).toContain('a');
  expect(names).toContain('a');
  expect(absent).toContain('a');
  expect(all.TEXT).toContain('a');
  expect(all[name]).toContain('a');
  expect(all.gone).toContain('a');
  expect(library.NAMES).toContain('a');
  expect(known.text).toContain('a');
  expect(known.gone).toContain('a');
  expect(known[name]).toContain('a');
  expect(spread.ids).toContain('a');
  expect(doubled.ids).toContain('a');
  expect(twice.ids).toContain('a');
  expect(getter.ids).toContain('a');
  expect(typed.ids).toContain('a');
  expect(changing.ids).toContain('a');
  expect(local.text).toContain('a');
}
