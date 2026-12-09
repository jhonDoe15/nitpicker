import * as ax from 'axios';
import { create as make } from 'axios';
import { create as other } from 'other';
import def from 'axios';
import { "create" as quoted } from 'axios';

const alias = make;
let changing = make;

export function calls(create: () => void, axios: { create(): void }) {
  ax.create();
  ax["create"]();
  make();
  alias();
  quoted();
  other();
  create();
  axios.create();
  changing();
  def.create();
  return { def };
}
