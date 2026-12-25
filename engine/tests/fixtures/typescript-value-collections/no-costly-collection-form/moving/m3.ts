export const T = ({ rows, input }: P) => rows.map((r) => show({ onClick: () => { open(input.users.find((x) => x.id === r.userId)); } }));
