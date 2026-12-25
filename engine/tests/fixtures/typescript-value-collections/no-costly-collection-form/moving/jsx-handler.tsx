export const T = ({ rows, users }: P) => rows.map((r) => <button onClick={() => open(users.find((x) => x.id === r.userId))} />);
