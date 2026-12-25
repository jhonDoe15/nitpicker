export declare class GraphQLClient {
  constructor(url: string);
  setHeader(name: string, value: string): GraphQLClient;
  request<T>(query: string, variables?: object): Promise<T>;
}
