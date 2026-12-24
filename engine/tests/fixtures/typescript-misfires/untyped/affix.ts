const TEST_ROOT = /src\/test\/java$/u;
export const moved = root.replace(TEST_ROOT, 'src/test/kotlin');
const FILE_PATH = new RegExp('/.*$');
export const shown = text.replace(FILE_PATH, 'this file');
export const stripped = url.replace(basePath, '');
