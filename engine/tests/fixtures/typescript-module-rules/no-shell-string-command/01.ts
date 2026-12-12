import bunyan from 'bunyan';
const log = bunyan.createLogger({ name: 'app' });
import { spawn } from "node:child_process"; spawn("ls", [dir], { shell: true });