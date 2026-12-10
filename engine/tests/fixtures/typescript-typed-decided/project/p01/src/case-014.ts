declare function go(): void; export class B { get a(): number { return Math.random(); } f() { if (this.a > 1) { return; } if (this.a > 2) { go(); } } }
