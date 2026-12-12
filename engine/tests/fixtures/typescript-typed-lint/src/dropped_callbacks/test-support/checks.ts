export declare function supportCheck(count: number): (context: { sessions: number }) => void;
export declare function supportThunk(): () => void;
export declare const supportBus: { fire(): () => void; on(handler: () => void): () => void };
