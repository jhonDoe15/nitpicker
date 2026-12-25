import { join } from "node:path";
export const load = (base, name) => fetch(join(base, name));
