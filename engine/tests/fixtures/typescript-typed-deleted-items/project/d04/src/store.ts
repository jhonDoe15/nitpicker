export interface Item { id: string; isDeleted: boolean; label: string }
export declare const items: readonly Item[];
export declare function getItemsIncludingDeleted(): readonly Item[];
export declare function withDeletedItems(): readonly Item[];
export declare const trash: readonly Item[];
