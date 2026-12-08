import bunyan from 'bunyan';
const log = bunyan.createLogger({ name: 'app' });
import { open } from "node:fs/promises"; import path from "node:path"; export async function f(name) { return open(path.join("/srv", name)); }