import { Holder, take, over, type Shape } from "./shapes";
export const a: Shape = { name: "", flag: false, 'quoted': "", ['computed']: "", tpl: ``, hex: 0x0 as any, dec: 0.0 as any, exp: 0e0 as any, neg: -0 as any, big: 0n as any };
export const b: Shape = { nested: { inner: "" } };
export const c: Shape[] = [{ listed: "" }];
export function give(shape: Shape) { return shape; }
give({ passed: "" });
export function write(shape: Shape) { shape.code = ""; shape['element'] = ""; shape.compound ||= ""; }
export const made = [new Holder(""), new Holder("a", ""), take(""), take("a", false), take("a", true, "", ""), over("a", "")];
