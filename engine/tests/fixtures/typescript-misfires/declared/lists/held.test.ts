import type { Either, Extended, Hiding, Indexed, Joined, Kept, Lists, Loop, Row, Tables, Texts } from './held';
import type { Both, Chosen, Keyed, Paired, Replaced, Rest, Text, Unknown, Without } from './held';
import { cutElsewhere, cutHere, cutLater, cutOf, cutThrough, cutTwice, cutUnset, loaded, reportOf, row, rows, table, written } from './held';

export function typed(extended: Extended, joined: Joined, kept: Kept, tables: Tables) {
  expect(row.ids).toContain('a');
  expect(row.inner.names).toContain('a');
  expect(row.inner.rows[0].ids).toContain('a');
  expect(row.inner.rows[0]!.inner.rows).toContain('a');
  expect(rows[0]?.ids).toContain('a');
  expect(table.a).toContain('a');
  expect(tables.a).toContain('a');
  expect(extended.ids).toContain('a');
  expect(joined.ids).toContain('a');
  expect(kept.ids).toContain('a');
}

export async function results(values: unknown, given?: Row) {
  const report = reportOf('a');
  const { ids, inner: { names: own } } = reportOf('a');
  const [first] = rows;
  let later = written('a');
  later = written('b');
  expect(report.ids).toContain('a');
  expect(ids).toContain('a');
  expect(own).toContain('a');
  expect(first.ids).toContain('a');
  expect(later.ids).toContain('a');
  expect(written('a').ids).toContain('a');
  expect((await loaded()).ids).toContain('a');
  expect((values as Row).ids).toContain('a');
  expect((<Row>values).ids).toContain('a');
  expect((reportOf('a').ids as unknown)).toContain('a');
  expect(given?.ids ?? []).toContain('a');
  expect(given?.ids || row.ids).toContain('a');
  for (const each of rows) {
    expect(each.ids).toContain('a');
  }
}

export function chosen(rest: Rest, unknown: Unknown<'title'>, paired: Paired, keyed: Keyed<string, Row>) {
  expect(keyed.ids).toContain('a');
  expect(paired.ids).toContain('a');
  expect(rest.ids).toContain('a');
  expect(unknown.ids).toContain('a');
  expect(cutElsewhere('a').ids).toContain('a');
}

export async function reported(values: any, hiding: Hiding, texts: Texts, indexed: Indexed, lists: Lists, loop: Loop, either: Either) {
  expect(row.title).toContain('a');
  expect(row.gone).toContain('a');
  expect(row.read).toContain('a');
  expect(row[0]).toContain('a');
  expect(rows[0].title).toContain('a');
  expect(rows.ids).toContain('a');
  expect(hiding.ids).toContain('a');
  expect(texts.a).toContain('a');
  expect(indexed.title).toContain('a');
  expect(indexed.other).toContain('a');
  expect(lists.other).toContain('a');
  expect(loop.next.next.next).toContain('a');
  expect(either.ids).toContain('a');
  expect(reportOf('a').title).toContain('a');
  expect(cutOf('a').ids).toContain('a');
  expect(cutHere('a').ids).toContain('a');
  expect(loaded().ids).toContain('a');
  expect((await loaded()).title).toContain('a');
  expect(written('a').title).toContain('a');
  expect((values as Texts).a).toContain('a');
  expect(values.ids ?? []).toContain('a');
  expect(values && row.ids).toContain('a');
}

export function replaced(own: Replaced, kept: Chosen, without: Without, both: Both, text: Text, isList: boolean) {
  expect(own.ids).toContain('a');
  expect(kept.ids).toContain('a');
  expect(without.ids).toContain('a');
  expect(both.ids ?? []).toContain('a');
  expect(isList ? ['a'] : (text as Text)).toContain('a');
  expect(cutThrough('a').ids).toContain('a');
  expect(cutLater('a').ids).toContain('a');
  expect(cutTwice('a').ids).toContain('a');
  expect(cutUnset('a').ids).toContain('a');
  expect(table).toContain('a');
}
