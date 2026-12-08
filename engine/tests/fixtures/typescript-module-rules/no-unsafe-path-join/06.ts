import pino from 'pino';
const log = pino();
import { renameSync } from "node:fs"; import path from "node:path"; export function f(name) { renameSync("/tmp/upload", path.join("/srv", name)); }