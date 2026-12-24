import type { GeoClient } from "./geo-client";

export class Addresses {
  constructor(private readonly geo: GeoClient) {}

  private async position(address: string): Promise<string> {
    return this.geo.locate(address.trim());
  }

  async positions(addresses: string[]): Promise<string[]> {
    return Promise.all(addresses.map((address) => this.position(address)));
  }
}
