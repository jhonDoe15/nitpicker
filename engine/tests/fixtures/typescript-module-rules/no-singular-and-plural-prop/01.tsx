import { z } from 'zod';
import * as v from 'valibot';
import { memo, forwardRef } from 'react';
type Item = { id: string };
export interface ListProps {
  item?: Item;
  items?: Item[];
  child?: Node;
  children?: readonly Node[];
  index?: number;
  indexes?: Array<number>;
  indices?: ReadonlyArray<number>;
  entry?: Item | undefined;
  entries?: (Item)[] | null;
  'value'?: string;
  values?: string[];
}
export type FetchOptions = { tag?: string; tags?: string[] } & { box?: Box; boxes?: Box[] };
export type QueryParams = { id?: string } | { ids?: string[]; id?: string };
type Hidden = { name?: string; names?: string[] };
export type FromHidden = Hidden;
export type FilterConfig = Hidden;
export interface OtherShape { key?: string; keys?: string[] }
export function find(id?: string, ids?: string[], person: Person = me, people?: Person[]): void {}
export const search = (query?: string, queries?: string[]) => {};
export class Repo {
  load(row?: Row, rows?: Row[]): void {}
  private hidden(row?: Row, rows?: Row[]): void {}
  #secret(row?: Row, rows?: Row[]): void {}
  constructor(public readonly city?: City, public cities?: City[]) {}
}
function local(key?: string, keys?: string[]) {}
export { local };
export default function (word?: string, words?: string[]) {}
export const Card = (props: { title?: string; titles?: string[] }) => <div />;
export const Memo = memo(function (props: { tag?: string; tags?: string[] }) {
  return <span />;
});
export const Wrapped = forwardRef<HTMLDivElement, { leaf?: string; leaves?: string[] }>((props, ref) => <div ref={ref} />);
const Typed: React.FC<{ mouse?: M; mice?: M[] }> = () => (cond ? <div /> : null);
function lower(props: { axis?: A; axes?: A[] }) {
  return <div />;
}
function Upper(props: { analysis?: A; analyses?: A[] }) {
  if (x) return null;
  return x && <div />;
}
function NotJsx(props: { foot?: F; feet?: F[] }) {
  return null;
}
const schema = z.object({
  user: z.string().optional(),
  users: z.array(z.string()).optional(),
  tag: z.string().nullish(),
  tags: z.string().array().min(1).optional(),
  city: z.string().describe('x').optional(),
  cities: z.array(z.string().describe('x')).default([]),
  key: z.string(),
  keys: z.array(z.string()).optional(),
});
const vschema = v.object({ party: v.optional(v.string()), parties: v.optional(v.array(v.string())) });
const piped = v.object({ ox: v.optional(v.pipe(v.string())), oxes: v.optional(v.array(v.pipe(v.string()))) });
const plain = notZod.object({ item: z.string().optional(), items: z.array(z.string()).optional() });
export class Decorated {
  constructor(@d() tile?: string, @d() tiles?: string[]) {}
}
import type { z as zt } from 'zod';
const typeOnly = zt.object({ sheet: zt.string().optional(), sheets: zt.array(zt.string()).optional() });
