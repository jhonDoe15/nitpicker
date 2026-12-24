import { describe, expect, it } from 'vitest';
import { libraryMessage } from './domain-messages.mts';

describe('the message about a library the domain uses', () => {
  it('is refused for a rule without one', () => {
    expect(() => libraryMessage('nowhere', { owner: 'Order', used: 'fs' })).toThrow(
      'No library message for nowhere',
    );
  });
});
