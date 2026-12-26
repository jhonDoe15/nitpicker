package lambdas

class Bag {
  val size = 1
  val items: List<Item> = listOf()
  val found = mutableListOf<Item>()
  val sets: Set<Item>? = null
  val untyped = listOf(1)
  val constant = 1
  val odd: Item<Item> = Item()
  val pair: Map<String, Item> = mapOf()
  val stars: List<*> = listOf(1)

  fun put(item: Item) = this
  fun fill(count: Int, block: Bag.() -> Unit, after: (Bag) -> Unit) = this
  fun plainly(block: ((Bag) -> Unit)?) = this
  fun with(block: Bag.() -> Unit) = this
  fun loosely(block: Any) = this
  fun typed(block: Handler) = this
  fun lambdaless(block) = this

  fun run() {
    put(Item())
    val block: Bag.() -> Unit = { put(Item()) }
    val plain: (Bag) -> Unit = { put(Item()) }
    val open = { put(Item()) }
    val handler: Handler = { put(Item()) }
    fill(1, { put(Item()) }, { put(Item()) })
    fill(1, { size }) { size }
    plainly { put(Item()) }
    loosely { put(Item()) }
    typed { put(Item()) }
    untyped { put(Item()) }
    lambdaless { put(Item()) }
    unknown { put(Item()) }
    unknown { size }
    lazy { put(Item()) }
    plainly({ put(Item()) })
    plainly((label@{ put(Item()) }))
    plainly(@Marked { put(Item()) })
    values[{ put(Item()) }]
    val made = object : Runnable {
      override fun run() {
        put(Item())
        size
      }
    }
  }
}

class Item {
  val name = "item"
  val bag = Bag()

  fun use() = name
}

typealias Handler = (Bag) -> Unit

fun scopes(bag: Bag, other: Mystery, many: List<Item>?, array: Array<Item>, loose: List<List<Item>>) {
  bag.apply { put(Item()) }
  bag.apply { put() }
  bag.apply { size() }
  bag.apply { scopes() }
  bag.apply { this.size }
  bag.apply { size }
  bag.run { put(Item()) }
  with(bag) { put(Item()) }
  with(bag.items) { first() }
  run { bag.put(Item()) }
  buildString { append(bag.size) }
  other.apply { put(Item()) }
  Item().apply { missing() }
  bag.let { it.put(Item()) }
  bag.also { given -> given.put(Item()) }
  bag.let { (first, second) -> first.put(Item()) }
  bag.let { a, b -> a.put(Item()) }
  bag.unknown { it.put(Item()) }
  many.forEach { it.use() }
  many!!.map { item -> item.use() }
  array.any { it.use() }
  loose.forEach { it.use() }
  bag.items.forEach { it.use() }
  many.fold(1) { it.use() }
  let { it.use() }
  forEach { it.use() }
  scopes(bag, other, many, array, loose) { it.use() }
  val declared: MutableList<Item> = mutableListOf()
  val created = mutableListOf<Item>()
  val named = ArrayList(1)
  val text = "text"
  val lazily by lazy { Item() }
  declared.forEach { it.use() }
  created.forEach { it.use() }
  named.forEach { it.use() }
  text.forEach { it.use() }
  lazily.forEach { it.use() }
  nowhere.forEach { it.use() }
  for (item in many) {
    item.use()
  }
  val (one: List<Item>, two) = pair()
  one.forEach { it.use() }
  bag.let { inner -> inner.items }.forEach { it.use() }
  bag.let { it.forEach { inner -> inner.use() } }
  bag.let { it.items.forEach { inner -> inner.use() } }
  val alone: (Item) -> Unit = { it.use() }
  array.also(fun(given) { given.use() })
  bag.also { }.put(Item())
  bag.takeIf { it.size == 1 }?.put(Item())
  other.also { }.put(Item())
  also { }
}

fun functions(one: (Int) -> Int, two: List<Item>?) {
  one.forEach { it.use() }
  two.forEach { it.use() }
}

fun Bag.each() {
  items.forEach { it.use() }
  found.forEach { it.use() }
}

class Wide : Bag() {
  fun all() {
    items.forEach { it.use() }
    found.forEach { it.use() }
    sets.forEach { it.use() }
    untyped.forEach { it.use() }
    constant.forEach { it.use() }
    odd.forEach { it.use() }
    pair.forEach { it.use() }
    stars.forEach { it.use() }
  }
}

fun setter(bag: Bag, vararg blocks: (Bag) -> Unit) {
  setter(bag, { it.size }, { it.size }, { it.size })
  setter(bag, { size }, { size }, { bag.each() })
  blocks.forEach { it.use() }
  bag.items.apply { put(Item()) }
}

object Quiet {
  fun hush(bag: Bag) = bag.apply {
    val inner = Item()
    inner.use()
    fun local() {}
    local()
    each()
    Item()
    Quiet
  }
}
