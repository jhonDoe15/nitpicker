declare const p: string; declare function f(...a: any[]): any; declare const o: any;
let dir = 'x'; ({ a: (dir as any) = '/z/' } = { a: 'q' }); p.startsWith(dir);
