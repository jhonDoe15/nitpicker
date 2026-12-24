export declare class Octokit {
  constructor(options?: object);
  rest: { issues: { get(options: { issue_number: number }): Promise<{ data: { title: string } }> } };
  request(route: string, options?: object): Promise<{ data: any }>;
}
