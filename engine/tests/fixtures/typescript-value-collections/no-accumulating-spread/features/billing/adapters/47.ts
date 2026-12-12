let out = [];
while (more()) {
  out = [f(...out), next()];
}