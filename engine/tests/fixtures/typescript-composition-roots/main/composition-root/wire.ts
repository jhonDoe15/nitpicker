declare const flag: boolean;
declare const optional: { value?: number } | undefined;
declare function wire(value: unknown): void;

wire(flag ? optional?.value : 0);
wire(optional?.value ?? 1);
const env = process.env;
wire(env);
