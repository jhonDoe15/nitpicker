export declare class Octokit {
  constructor(options?: object);
  rest: { issues: { get(options: { issue_number: number }): Promise<{ data: { title: string } }> } };
  log: { info(message: string): any; debug(message: string): any };
  graphql(query: string, values?: object): Promise<any>;
  paginate: { iterator(route: string): AsyncIterable<{ data: { id: number }[]; url: string }> };
  request(route: string, options?: object): Promise<{ data: any }>;
}
