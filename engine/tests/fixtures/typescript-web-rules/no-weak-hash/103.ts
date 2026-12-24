import { createHash, createSign, pbkdf2Sync } from 'node:crypto'; const passwords = { bucketOf(v) { return createHash('md5').update(v).digest('hex'); } };
