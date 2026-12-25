export interface graphql {
  <T>(query: string, variables?: object): Promise<T>;
  defaults(settings: object): graphql;
}
export declare const graphql: graphql;
