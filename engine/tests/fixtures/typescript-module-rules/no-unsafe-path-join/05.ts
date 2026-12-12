import fs from 'node:fs';
import path from 'node:path';
import { exec, spawn, execFile } from 'node:child_process';
import { readdirSync, readFileSync } from "node:fs"; let { join } = require("node:path"); function f(dir, extra) { join = extra; return readdirSync(dir).map(name => readFileSync(join(dir, name))); }