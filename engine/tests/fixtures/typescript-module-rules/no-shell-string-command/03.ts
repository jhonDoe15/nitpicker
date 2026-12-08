import pino from 'pino';
const log = pino();
import { spawn } from "node:child_process"; spawn("cmd.exe", ["/c", cmd]);