import picomatch from "picomatch";
declare const x: any, xs: any[];
export function f(g: any) { for (const x2 of xs) { picomatch(g); (g satisfies any) = x; } }
export function f2(g: any) { for (const x2 of xs) { picomatch(g); (g satisfies any)++; } }
export function f3(g: any) { for (const x2 of xs) { picomatch(g); ((g as any) as any) = x; } }
export function f4(g: any) { for (const x2 of xs) { picomatch(g); (g as any) = x; } }
export function f5(g: any) { for (const x2 of xs) { picomatch(g); (g! satisfies any) += 1; } }
