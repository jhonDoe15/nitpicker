import Ajv from "ajv";
export function valid(data: unknown) { return new Ajv().compile({ type: "object" })(data); }