import { describe, it } from 'vitest';

const saved = process.env.TOKEN;

describe('env', () => {
  it('puts it back', () => {
    try {
      process.env.TOKEN = 'y';
    } finally {
      process.env.TOKEN = saved;
    }
  });
});
