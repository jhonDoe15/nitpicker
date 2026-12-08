/** @deprecated use next */
export function old(): void {}
export function next(): void {}
/**
 * Something.
 *   * @deprecated
 */
export const value = 1;
/** @deprecatedx */
/* @deprecated plain block */
// @deprecated line
/**
@deprecated */
export const alias = next;
export const plain = value;
export type Next = typeof next;
export type OldShape = Shape;
export type Shape = { a: number };
export type Generic<T> = Shape;
export type Args = Shape<string>;
export type Paren = (Shape);
const local = 1;
export { local };
export { local as renamed };
export { local as default };
export { next as nextAgain, value as "quoted value" };
export { thing as other } from './other';
export const twin = local, again = local;
export let mutable = value;
export enum Kind { A }
export const kindAlias = Kind;
export class Klass {}
export const klassAlias = Klass;
export declare function declared(): void;
export const declaredAlias = declared;
interface Hidden {}
export type HiddenAlias = Hidden;
export { next as next };
