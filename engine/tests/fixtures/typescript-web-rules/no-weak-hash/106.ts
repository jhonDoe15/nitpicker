import { createHash, createSign, pbkdf2Sync } from 'node:crypto'; function shardOf(a, b) { return pbkdf2Sync(a, b, 1, 16, 'md5'); }
