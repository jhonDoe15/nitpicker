export class Databases {
  private readonly clients = new Map<string, Promise<Client>>();
  client(pluginId: string, connector: Connector, deps: { logger: Logger }) {
    const known = this.clients.get(pluginId);
    if (known) return known;
    const client = connector.getClient(pluginId, deps);
    this.clients.set(pluginId, client);
    return client;
  }
}
