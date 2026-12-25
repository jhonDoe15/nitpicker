export class Messages {
  private readonly messages = new Map<string, Message>();
  update(feedId: string, messageId: string, data: string): Message {
    const key = `${feedId}:${messageId}`;
    const message = this.messages.get(key);
    if (message === undefined) throw new Error('not found');
    if (message.closed) return message;
    const updated = { ...message, data };
    this.messages.set(key, updated);
    return updated;
  }
}
