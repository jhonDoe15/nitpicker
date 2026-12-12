
function write(value, format) {
  if (value == null) {
    out.append('null');
  }
  let chosen = format;
  if (chosen == null) {
    chosen = formats.get(value.constructor);
  }
  out.append(String(chosen));
}