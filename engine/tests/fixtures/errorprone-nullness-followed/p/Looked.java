package p;

import lib.Env;

class Looked {
  boolean on(Env env) {
    Boolean enabled = env.get("enabled", Boolean.class);
    return enabled != Boolean.FALSE;
  }
}
