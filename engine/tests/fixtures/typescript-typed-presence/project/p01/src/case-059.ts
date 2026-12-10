import { Holder, Level, take, type Shape } from "./shapes";
declare function use(...values: unknown[]): void;
export class Self { label?: string; me(): this | undefined { return this; } check() { const me = this.me(); return [me ? [me] : 1, this.label ? this.label.trim() : 2]; } wipe() { this.label = ""; } }
