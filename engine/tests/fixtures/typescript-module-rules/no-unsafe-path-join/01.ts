import bunyan from 'bunyan';
const log = bunyan.createLogger({ name: 'app' });
import { readFileSync } from "node:fs"; import path from "node:path"; export function f(name) { return readFileSync(path.join("/srv", name)); if (path.relative("/srv", name)) { return 1; } }