package shop

class Reads(val owner: Owner) {
  fun reads(map: Map<String, Order>, key: String, items: List<Order>): Any? {
    val a = map[key]
    val b = map.get(key)
    val c = map.getOrElse(key) { items.first() }
    val d = map.put(key, items)
    val e = with(owner) { name }
    val f = with({ 1 }) { 2 }
    val g = run(key) { items }
    val h = items.map { it.id }
    val i = items.also { print(it) }
    val j = "pre " + key + "mid" + map.size + "end"
    val k = "" + key
    val l = "a\n$key b ${map.size}"
    val m = "$key"
    val n = if (key == "a") map else items
    val o = when (key) { "a" -> map; else -> items }
    val p = !items.isEmpty()
    val q = -key.length
    val r = key as String
    val s = key is String
    val t = items ?: map
    val u = items.size > 1 && map.size > 1
    val v = this::reads
    val w = ::reads
    val x = key::length
    val y = this.owner
    val z = this[key]
    val aa = String::class
    val ab = object : Runnable { override fun run() {} }
    val ac = try { map } catch (failure: Exception) { items }
    val ad = map.contains()
    val ae = map.get()
    val af = items.let({ it })
    val ag = factory()(key)
    val ah = items.let(key)
    val ai = if (key.isEmpty()) {} else { items }
    val aj = items.owner.name
    val ak = map.size * 2 + key
    return throw IllegalStateException(key)
  }

  fun labels(items: List<Order>) {
    items.forEach { return@forEach }
    items.forEach own@{ return@own }
    items.map { return@map it.id }
    items.map inner@{ outer -> outer.tags.map { return@inner outer.id } }
    items.map(fun(item): Int { return item.id });
    { return@labels }
    val kept = { items.map { return@labels } }
    return@labels
  }

  val size: Int
    get() {
      return@size owner.size
    }

  fun hosts(items: List<Order>) {
    items.forEach((label@ @Fast { print(it) }))
    val held = { items }
    Wrapped({ items })
    with(owner, { items })
  }
}
