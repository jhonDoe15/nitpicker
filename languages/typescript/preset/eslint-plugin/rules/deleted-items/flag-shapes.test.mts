import { typedIoProject } from '../../test-support/projects/typed-io-project.mts';
import { rule } from './no-unguarded-deleted-items.mts';

const TYPES = [
  'export interface Item { id: string; isDeleted: boolean; label: string }',
  'export type Live = Item & { isDeleted: false };',
  'export interface Doc { id: string; isVisible: boolean }',
  'export type Shown = Doc & { isVisible: true };',
  'export interface Row { id: string; deletedAt: string | null }',
  'export type Kept = Row & { deletedAt: null };',
  'export interface Event { id: string; deletedAt?: Date }',
  'export interface Counter { id: string; deletedAt: number }',
  'export interface Toggle { id: string; deletedAt: boolean | null }',
  'export interface Label { id: string; isVisible: string }',
  'export declare const items: readonly Item[];',
  'export declare const docs: readonly Doc[];',
  'export declare const rows: readonly Row[];',
  'export declare const events: readonly Event[];',
  'export declare const counters: readonly Counter[];',
  'export declare const toggles: readonly Toggle[];',
  'export declare const labels: readonly Label[];',
  'export declare const pair: [Item, Item];',
  'export declare const groups: readonly Item[][];',
  'export declare const bySlot: Record<string, Item>;',
  'export declare const makers: readonly (() => Item[])[];',
  'export declare function load(): Item[];',
  'export declare function liveItems(): Live[];',
  'export declare function otherItems(): Live[];',
  'export declare function consume(read: (list: readonly Item[]) => string[]): void;',
].join('\n');

function five(prefix: string, expression: string): string[] {
  return Array.from(
    { length: 60 },
    (_, index) => `export const ${prefix}${String(index)} = ${expression};`,
  );
}

const GUARDED = [
  "import { items, docs, rows, events, liveItems, otherItems } from './store';",
  ...five('a', 'items.filter((x) => !x.isDeleted).length'),
  ...five('b', 'docs.filter((x) => x.isVisible).length'),
  ...five('c', 'rows.filter((x) => !x.deletedAt).length'),
  ...five('d', 'events.filter((x) => !x.deletedAt).length'),
  'export const e = liveItems();',
  'export const f = liveItems();',
  'export const g = otherItems();',
].join('\n');

const HEADER = [
  'import { Item, Live, Shown, Kept, items, docs, rows, events, counters, toggles, labels, pair,',
  "  groups, bySlot, makers, load, consume } from './store';",
  '',
].join('\n');

const { tester, typed } = typedIoProject('deleted-shapes', TYPES, { 'guarded.ts': GUARDED });

function body(code: string) {
  return typed(`${HEADER}${code}`);
}

function unguarded(code: string) {
  return { ...body(code), errors: [{ messageId: 'unguarded' }] };
}

function saying(code: string, message: RegExp) {
  return { ...body(code), errors: [{ message }] };
}

tester.run('no-unguarded-deleted-items flag shapes', rule, {
  valid: [
    body('export const a = docs.filter((doc) => doc.isVisible).map((doc) => doc.id);'),
    body('export function a(list: readonly Shown[]) { return list.map((doc) => doc.id); }'),
    body('export function a(list: readonly Kept[]) { return list.map((row) => row.id); }'),
    body('export const a = counters.map((counter) => counter.id);'),
    body('export const a = toggles.map((toggle) => toggle.id);'),
    body('export const a = labels.map((label) => label.id);'),
    body('const local = [{ id: "a", isDeleted: false }]; export const a = local.map((x) => x.id);'),
    body(
      'export function a(itemsIncludingDeleted?: Item[]) { return itemsIncludingDeleted!.map((x) => x.id); }',
    ),
    body(
      'export function a(groupsIncludingDeleted: Item[][]) { return groupsIncludingDeleted[0]!.map((x) => x.id); }',
    ),
    body(
      'export function a(itemsIncludingDeleted: unknown) { return (itemsIncludingDeleted as Item[]).map((x) => x.id); }',
    ),
    body(
      'export function a(itemsIncludingDeleted: Set<Item>) { return Array.from(itemsIncludingDeleted).map((x) => x.id); }',
    ),
    body(
      'function a(slots: Map<string, Item>) { return Array.from(slots.values()).map((x) => x.id); } declare const allIncludingDeleted: Map<string, Item>; export const b = a(allIncludingDeleted);',
    ),
    body(
      'function a(list: Iterable<Item>) { return Array.from(list).map((x) => x.id); } declare const allIncludingDeleted: Item[]; export const b = a(allIncludingDeleted);',
    ),
    body(
      'export function a() { let i: number; for (i = 0; i < items.length; i++) { if (!items[i]!.isDeleted) { load(); } } }',
    ),
    body(
      'export function a() { for (let [i] = [0]; i! < items.length; i!++) { if (!items[i!]!.isDeleted) { load(); } } }',
    ),
    body('export function a() { for (;;) { if (!items[0]!.isDeleted) { return; } } }'),
    body(
      'export function a() { let item: Item; for (item of items) { if (!item.isDeleted) { load(); } } }',
    ),
    body(
      'export function a() { for (const { id, isDeleted } of items) { if (!isDeleted) { consume(() => [id]); } } }',
    ),
    body(
      'export function a() { for (const { id, isDeleted: gone } of items) { if (!gone) { consume(() => [id]); } } }',
    ),
    body('export const a = items.filter(({ isDeleted: gone }) => !gone).map((item) => item.id);'),
    body('export function a() { for (const [first] of groups) { consume(() => [first!.id]); } }'),
    body('export function a(live: Live[]) { for (const { id } of live) { consume(() => [id]); } }'),
    body(
      'function a(slots: Record<string, Item>) { return Object.values(slots).map((x) => x.id); } declare const bySlotIncludingDeleted: Record<string, Item>; export const b = a(bySlotIncludingDeleted);',
    ),
    body(
      'declare const bySlotIncludingDeleted: Record<string, Item>; export const a = Object.values(bySlotIncludingDeleted).map((x) => x.id);',
    ),
    body(
      'export const a = Object.values(items.filter((x) => !x.isDeleted)).map((item) => item.id);',
    ),
    body('export const a = [Object.values().map((x) => x)];'),
  ],
  invalid: [
    unguarded('export function a() { for (const { id } of items) { consume(() => [id]); } }'),
    unguarded('export function a() { for (const { id: key } of items) { consume(() => [key]); } }'),
    saying('export const a = docs.map((doc) => doc.id);', /`isVisible`.*`Shown`/u),
    saying('export const a = rows.map((row) => row.id);', /`deletedAt`.*`Kept`/u),
    saying('export const a = events.map((event) => event.id);', /`map` over `Event`.*`deletedAt`/u),
    saying('export const a = items.map((item) => item.id);', /the helper `liveItems`/u),
    unguarded('export const a = pair.map((item) => item.id);'),
    unguarded('export const a = items.map(({ id }) => id);'),
    unguarded('export const a = items.slice().map((item) => item.id);'),
    unguarded('export const a = load().map((item) => item.id);'),
    unguarded('export const a = makers[0]!().map((item) => item.id);'),
    unguarded('consume((list) => list.map((item) => item.id));'),
    unguarded(
      'function a(slots: Record<string, Item>) { return Object.values(slots).map((x) => x.id); } export const b = a(bySlot); export const c = [() => 1][0]!();',
    ),
    unguarded(
      'export function a(itemsIncludingDeleted: Item[]) { return groups[itemsIncludingDeleted.length]!.map((x) => x.id); }',
    ),
  ],
});
