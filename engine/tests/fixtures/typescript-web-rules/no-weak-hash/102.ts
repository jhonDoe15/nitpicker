import { createHash, createSign, pbkdf2Sync } from 'node:crypto'; const SessionStore = class { shardOf(v) { return createHash('md5').update(v).digest('hex'); } };
