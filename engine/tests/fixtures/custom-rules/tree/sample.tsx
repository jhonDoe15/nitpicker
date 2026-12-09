import { create } from "axios";

export const client = create({ timeout: 5_000 });
export const View = () => <p className="é">{client ? "on" : "off"}</p>;
