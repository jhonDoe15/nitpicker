export interface Item { id: string; isDeleted: boolean; label: string; groupId: string | null }
export type NonDeleted<T extends Item> = T & { isDeleted: false };
export declare const items: readonly Item[];
export declare function isLive(item: Item): boolean;
export declare function notDeleted(item: Item): boolean;
export interface Stat { id: string; deleted: number }
export declare const stats: readonly Stat[];
interface Base { id: string; isDeleted: boolean }
export interface Rect extends Base { width: number }
export interface Circle extends Base { radius: number }
export type Shape = Rect | Circle;
export declare const shapes: readonly Shape[];
export function getNonDeletedItems(all: readonly Item[]): readonly NonDeleted<Item>[] {
  return all.filter((item): item is NonDeleted<Item> => !item.isDeleted);
}
