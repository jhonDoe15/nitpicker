import bunyan from 'bunyan';
const log = bunyan.createLogger({ name: 'app' });
import { execFileSync } from "node:child_process"; execFileSync(program, [], { shell: "/bin/sh" });