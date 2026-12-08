import bunyan from 'bunyan';
const log = bunyan.createLogger({ name: 'app' });
import { truncateSync } from "node:fs"; import path from "node:path"; export function f(name) { truncateSync(path.join("/srv", name)); }