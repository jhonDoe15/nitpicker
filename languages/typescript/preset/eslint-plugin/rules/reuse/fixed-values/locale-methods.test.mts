import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import {
  reported,
  silent,
} from '../../collections/costly-forms/forms/test-support/marked-cases.mts';
import { rule } from '../reusable-object-per-call.mts';

const tester = typescriptRuleTester();
const perItem = (method: string, formatter: string) => ({
  messageId: 'localePerItem',
  data: { method, formatter },
});
const number = perItem('toLocaleString', 'Intl.NumberFormat');
const date = perItem('toLocaleDateString', 'Intl.DateTimeFormat');
const compare = perItem('localeCompare', 'Intl.Collator');

tester.run('reusable-object-per-call: locale methods with options, for every element', rule, {
  valid: [
    silent(
      'one value, not one for every element',
      `export const show = (total: number) => total.toLocaleString('en-US', { style: 'percent' });`,
    ),
    silent(
      'without options the engine keeps the formatter',
      `export const show = (totals: number[]) => totals.map((total) => total.toLocaleString('en-US'));`,
    ),
    silent(
      'names compared without options',
      `export const sort = (names: string[]) => names.toSorted((a, b) => a.localeCompare(b, 'de'));`,
    ),
    silent(
      'the options depend on the element',
      `export const show = (prices: Price[]) =>
  prices.map((p) => p.amount.toLocaleString('en-US', { style: 'currency', currency: p.currency }));`,
    ),
    silent(
      'a few values written in the source',
      `export const days = () =>
  [1, 2, 3].map((day) => new Date(2024, 0, day).toLocaleDateString('en-US', { weekday: 'short' }));`,
    ),
    silent(
      'a method with the same name that takes other arguments',
      `export const show = (rows: Row[]) => rows.map((row) => row.name.toLocaleString(row));`,
    ),
    silent(
      'one formatter, used for every element',
      `const MONEY = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD' });
export const show = (totals: number[]) => totals.map((total) => MONEY.format(total));`,
    ),
  ],
  invalid: [
    reported(
      'amounts in an iteration callback',
      `export const show = (totals: number[]) =>
  totals.map((total) => «total.toLocaleString('en-US', { style: 'currency', currency: 'USD' }));`,
      number,
    ),
    reported(
      'dates in a loop, with the options in a constant',
      `const SHORT = { dateStyle: 'short' } as const;
export function show(orders: Order[]) {
  const lines: string[] = [];
  for (const order of orders) lines.push(«order.paidAt.toLocaleDateString('en-GB', SHORT));
  return lines;
}`,
      date,
    ),
    reported(
      'the default locale with options',
      `export const show = (orders: Order[]) =>
  orders.map((order) => «order.paidAt.toLocaleTimeString(undefined, { timeStyle: 'short' }));`,
      perItem('toLocaleTimeString', 'Intl.DateTimeFormat'),
    ),
    reported(
      'the locale is the same for every element',
      `export const show = (totals: number[], locale: string) =>
  totals.map((total) => «total.toLocaleString(locale, { maximumFractionDigits: 2 }));`,
      number,
    ),
    reported(
      'names compared while sorting',
      `export const sort = (users: User[]) =>
  users.toSorted((a, b) => «a.name.localeCompare(b.name, 'en', { numeric: true }));`,
      compare,
    ),
    reported(
      'a comparator with a name',
      `const byName = (a: User, b: User) =>
  «a.name.localeCompare(b.name, undefined, { sensitivity: 'base' });
export const sort = (users: User[]) => [...users].sort(byName);`,
      compare,
    ),
    reported(
      'one cell of each row, with flatMap',
      `export const rows = (orders: Order[]) =>
  orders.flatMap((order) => [order.id, «order.total.toLocaleString('de', { style: 'percent' })]);`,
      number,
    ),
  ],
});
