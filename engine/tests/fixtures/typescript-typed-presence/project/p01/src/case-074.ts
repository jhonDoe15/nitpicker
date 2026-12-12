export interface Named { __index?: string }
export interface Keyed { [key: string]: string | undefined }
export function write(named: Named, keyed: Keyed) { named.__index = ""; keyed.other = ""; }
export function read(named: Named, keyed: Keyed) { return [named.__index ? named.__index : 0, keyed.value ? keyed.value : 1]; }
export function f(__index?: string) { return __index ? __index.length : 0; }
f("");
