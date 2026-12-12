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

changing = other;

let kept = make;
var once = def;
const { create: made, "create": quotedKey } = ax;
const { create } = def;
const { create: notAxios } = other;
const required = require('axios');
const { create: requiredCreate } = require('axios');
let reassigned = require('axios');
reassigned = other;

export function more() {
  kept();
  once.create();
  made();
  quotedKey();
  create();
  notAxios();
  required.create();
  requiredCreate();
  reassigned.create();
  require('axios').create();
}
