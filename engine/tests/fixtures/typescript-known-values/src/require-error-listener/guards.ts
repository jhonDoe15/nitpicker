import type { EventEmitter } from "node:events";
import { pipeline } from "node:stream/promises";
import type { Readable, Writable } from "node:stream";
export function guard(emitter: EventEmitter): void { emitter.on("data", () => {}).on("error", () => {}); }
export function ignore(emitter: EventEmitter): void { emitter.on("data", () => {}); }
export async function copy(input: Readable, output: Writable): Promise<void> { await pipeline(input, output); }
export async function drain(input: Readable): Promise<void> { for await (const chunk of input) { String(chunk); } }
export function each(input: Readable): void { for (const chunk of [input]) { String(chunk); } }
export function relay(emitter: EventEmitter): void { guard(emitter); }
export function inert(emitter: EventEmitter, hooks: ((value: object) => void)[]): void { once(); new Date; emitter.resume?.(); hooks[0](emitter); }
declare function once(): void;
export class Watcher { constructor(private source: EventEmitter) {} start(): void { this.source.on("error", () => {}); } }