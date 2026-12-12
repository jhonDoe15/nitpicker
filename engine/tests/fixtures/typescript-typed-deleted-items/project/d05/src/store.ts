export interface Doc { id: string; deletedAt: Date | null }
export interface Post { id: string; deletedAt?: string }
export interface Page { id: string; isVisible: boolean }
export interface Card { id: string; archived: boolean | undefined }
export interface Row { id: string; hidden?: boolean; deleted: boolean }
export class Note { id = ""; isDeleted = false }
export type Live<T> = T & { deletedAt: null };
export type VisiblePage = Page & { isVisible: true };
export declare const docs: Doc[]; export declare const posts: Post[]; export declare const pages: Page[];
export declare const cards: Card[]; export declare const rows: Row[]; export declare const notes: Note[];
export declare function liveDocs(): Live<Doc>[]; export declare function aliveDocs(d: Doc[]): Live<Doc>[];
export declare function shownPages(): VisiblePage[]; export declare function visiblePages(): VisiblePage[];
export declare const literal: { id: string; isDeleted: boolean }[];
