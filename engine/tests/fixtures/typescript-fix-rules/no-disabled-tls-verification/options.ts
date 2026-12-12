import https from 'node:https';

export const agent = new https.Agent({ rejectUnauthorized: false });
export const first = { rejectUnauthorized: false, keepAlive: true };
export const middle = { keepAlive: true, rejectUnauthorized: false, timeout: 1 };
export const last = { keepAlive: true,   rejectUnauthorized: false };
export const commented = { keepAlive: true, /* off */ rejectUnauthorized: false };
export const spaced = {
  keepAlive: true,
  strictSSL: false,
  timeout: 1,
};
export const trailing = {
  keepAlive: true,
  ignoreHTTPSErrors: true,
};
export const computed = { ['rejectUnauthorized']: false };
process.env.NODE_TLS_REJECT_UNAUTHORIZED = '0';
if (debug) process.env.NODE_TLS_REJECT_UNAUTHORIZED = '0';
export const value = (process.env.NODE_TLS_REJECT_UNAUTHORIZED = '0');
const settings = { tlsInsecure: false };
settings.tlsInsecure = true; process.env.NODE_TLS_REJECT_UNAUTHORIZED = '0';
export const flag = '--ignore-certificate-errors';
