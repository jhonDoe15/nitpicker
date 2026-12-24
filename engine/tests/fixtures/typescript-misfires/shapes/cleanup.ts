export class Client {
  async close() {
    await this.first.close();
    this.cache?.clear();
  }

  async stop() {
    await this.first.close();
    this.cache.clear();
  }

  async destroy() {
    await this.first.close();
    this?.cache.clear();
    this.items = [];
  }
}
