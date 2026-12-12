import picomatch from "picomatch";
export class C { g = "a"; next() { this.g += "x"; } f(xs: string[]) { for (const x of xs) { this.next(); picomatch(this.g)(x); } } }