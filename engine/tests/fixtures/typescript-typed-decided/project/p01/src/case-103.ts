declare function load(): void;
declare function pick(): number;
export class C { get v(): number { return pick(); } w = 1; f() { if (this.v > 1) { if (this.v > 0) return 1; } if (this.w > 1) { if (this.w > 0) return 2; } return 0; } }
