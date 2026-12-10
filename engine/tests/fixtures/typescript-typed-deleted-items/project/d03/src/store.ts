type ElementBase = Readonly<{ id: string; isDeleted: boolean; frameId: string | null }>;
export type Element = ElementBase & Readonly<{ type: "rect" }>;
export declare const elements: readonly Element[];
