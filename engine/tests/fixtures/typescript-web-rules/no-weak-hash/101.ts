import { createHash, createSign, pbkdf2Sync } from 'node:crypto'; const apiKeyShard = function (v) { return createHash('md5').update(v).digest('hex'); };
