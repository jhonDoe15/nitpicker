describe('orders', () => {
  it('saves', async () => {
    const button = cy.get('button');
    const stub = cy.stub();
    const chained = cy.get('a').find('b');
    const picked = flag ? cy.get('a') : cy.get('b');
    const { body } = cy.request('/x');
    const proto = cy.toString();
    const built = new cy.Wrapper();
    const later = cy.get('a').then;
    cy.pause();
    cy.get('a').pause();
    cy.get('a').its('b').pause();
    Cypress.env('x');
  });
  test('loads', async function () {
    cy.visit('/');
  });
  it('plain', () => {
    const now = cy.now('x');
    cy.get('x');
  });
  beforeEach(async () => {
    cy.visit('/');
  });
});
