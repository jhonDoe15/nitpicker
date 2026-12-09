export const Row = ({ item }: { item: { id: string } }) => (
  <>
    <label htmlFor="group-dn">DN</label>
    <input id="group-dn" />
  </>
);

export function Single() {
  return (
    <>
      <label htmlFor="one">One</label>
      <input id="one" />
    </>
  );
}
