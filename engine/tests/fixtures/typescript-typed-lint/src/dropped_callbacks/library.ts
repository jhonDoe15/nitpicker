export type Unsubscribe = () => void;
export type Context = { sessions: number };
export declare const store: { watchers(count: number): () => void; track(atom: string, onChange: () => void): () => void };
export declare const later: { stop(): Unsubscribe };
export declare function libraryCheck(count: number): (context: Context) => void;
export declare function libraryThunk(): () => void;
