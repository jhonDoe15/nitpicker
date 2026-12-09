import { afterEach, describe, vi } from 'vitest';

describe('é', () => { vi.useFakeTimers(); });
describe('日本', () => {
    vi.stubGlobal('日', 1);
});
