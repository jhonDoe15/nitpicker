import { createHash, createSign, pbkdf2Sync } from 'node:crypto'; const passwordCacheKey = (v) => createHash('md5').update(v).digest('hex');
