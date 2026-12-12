import Ajv from "ajv";
export function valid(data: unknown) { return new Ajv({ allErrors: true }).validate({ type: "string" }, data); }