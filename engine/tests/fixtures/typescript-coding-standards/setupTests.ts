import '@testing-library/jest-dom';
process.env.TZ = 'UTC';
if (process.env.CI) {
  process.env.DEBUG = '1';
}
