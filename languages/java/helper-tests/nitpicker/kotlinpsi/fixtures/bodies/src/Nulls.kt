package shop

val eager = load() ?: 1

val checked = load() == null

val anonymous = fun(a: String?) = a ?: "b"

fun nulls(a: String?, b: String?, c: Int): Boolean {
  val first = a ?: b ?: "c"
  val second = (a ?: b) ?: ("c")
  val sum = c + 1 ?: 2
  if (a == null) return false
  if (null != b && (c > 1 || !(a === null))) return true
  if ((a != null)) print(a) else null
  if (a != null) print(a) else (null)
  if (a == null) null else print(a)
  if (a == null) print(b)
  if (a != null) print(b)
  if (a == b) print(b)
  if (-c == 1) print(b)
  if (-(a == null)) print(b)
  while (a !== null) print(a)
  return a == null
}

class Named(val a: String?) {
  override fun toString(): String = a ?: "none"

  override fun equals(other: Any?): Boolean = other == null
}
