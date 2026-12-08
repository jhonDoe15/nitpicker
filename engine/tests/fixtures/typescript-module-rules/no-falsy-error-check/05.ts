import fs from 'node:fs';
import path from 'node:path';
import { exec, spawn, execFile } from 'node:child_process';
run().catch((err) => { const k = typeof err === "object" ? 1 : 2; return k; });