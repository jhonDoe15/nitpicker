package shop

class Holder(source: Source) {
  val plain = source
  val called = open()
  val chained = source.open(1)
  val two = source.open(1, 2)
  val text = "a"
  val mixed = "a ${source.name}"
  val typed = listOf<String>()
  val qualifiedType = source.of<Int>()
  val number = 1
  val lazily by lazy { print("b"); open(2) }
  val nothing by lazy {}
  val none by lazy(mode)
  val other by observed { 1 }
  val delegated by source
  val twice by lazy {} { open(3) }
  lateinit var late: String
  val enumValue = Source.Kind.OPEN
  val castOne = (source as Other).open()
  val sure = source!!.name
  val chosen = source.first ?: source.second
  val sum = source.first + source.second
  val self = this.name
  val selfCall = this.open()
  val itself = this
  val anonymous = object : Runnable {
    override fun run() {}
  }
  val made = factory()()

  fun locals(items: List<Item>) {
    val a = "text"
    val b = "text $a"
    val c = items
    val d = items.first.name
    val e = this
    val f = this.name
    val g = items.first()
    val h = (items.first() ?: return).name!!
    val i: List<String> = mutableListOf<String>()
    val j = 1
    val k = factory()()
    lateinit var l: String
    val (m, n: Int) = items.pair(a)
    for ((o, p) in items) print(o)
  }
}

