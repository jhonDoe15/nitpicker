declare const cy: { get(selector: string): unknown; pause(): void };

it('declared', async () => {
  const button = cy.get('button');
  cy.pause();
});
