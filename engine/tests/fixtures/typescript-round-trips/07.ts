export function decodeA(text: string) { return text; }
export function encodeA(value: string) { return value; }
export namespace N { export function encodeB(v: string) { return v; } export function decodeB(t: string) { return t; } }
export const { encodeC, decodeC } = { encodeC: (v: string) => v, decodeC: (t: string) => t };
export function encode_d(v: string) { return v; }
export function decodeD(t: string) { return t; }
export function packABCValue(v: string) { return v; }
export function unpackABCValue(t: string) { return t; }
export function packAbcValue(v: string) { return v; }
