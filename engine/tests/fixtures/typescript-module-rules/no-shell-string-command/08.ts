import bunyan from 'bunyan';
const log = bunyan.createLogger({ name: 'app' });
import { execFile } from "node:child_process"; execFile("/bin/zsh", ["-c", cmd]);