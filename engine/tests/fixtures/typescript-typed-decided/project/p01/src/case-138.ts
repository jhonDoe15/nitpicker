declare function load(): void;
declare function pick(): number;
import { counter } from "./case-000";
export function f() { if (counter > 1) { load(); if (counter > 0) return 1; } if (Math.PI > 3) { load(); if (Math.PI > 2) return 2; } return 0; }
