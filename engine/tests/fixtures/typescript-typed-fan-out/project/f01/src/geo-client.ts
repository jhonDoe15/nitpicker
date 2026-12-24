export class GeoClient {
  async locate(address: string): Promise<string> {
    const answer = await fetch(`https://geo.test/${address}`, { signal: AbortSignal.timeout(5000) });
    return answer.text();
  }
}
