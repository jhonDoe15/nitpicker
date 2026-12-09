declare const p: string; declare function f(...a: any[]): any; declare const o: any;
let dir = 'x'; (dir as any) = '/y/'; p.startsWith(dir);
