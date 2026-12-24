package shapes

import java.util.HashMap as makeMap

const val LIMIT = 1
val items = mutableListOf<Int>()
val seen: List<Int> = mutableListOf()
val nullable: kotlin.collections.List<Int>? = mutableListOf()
var changing = mutableListOf<Int>()
private val privateItems = mutableListOf<Int>()
val String.length2 get() = length
val lazily by lazy { mutableListOf<Int>() }
val lazyRead by lazy { listOf(1) }
val observed by Delegates.observable(1) { }
val provided by provider
val wrapped by (lazy { mutableListOf<Int>() })

abstract class Store {
  abstract val size: Int
  protected abstract val inner: Int
  private val _entries = mutableListOf<Int>()
  private var _changing = mutableListOf<Int>()
  private val _plain = 1
  private val _computed get() = mutableListOf<Int>()
  val entries: List<Int> = _entries
  val same = this._entries
  val changed: List<Int> = _changing
  val plain = _plain
  val computed = _computed
  val self = self
  val other = other.entries
  val missing = missing
  var variable = _entries
  val cast = (_entries as List<Int>)!!
  val called = _entries.toList()
  private val inside = _entries
  val name: String get() = "store"
  protected val guarded: String get() = "guarded"
  protected val half: String
    get() = "half"
  val stored: String = ""
    get() = field
  var written: Int = 0
    set(value) {
      field = value
    }
  var filled: Int
    get() = field
    private set(value) {
      field = value
    }
  var open: Int = 1
    private set
  lateinit var late: String
  val unset: Int
  val tagged = 1
    @Marked get
}

class Holder(val given: List<Int> = privateItems, private val kept: Int, protected var kin: Int, plain: Int)

class Creators {
  val applied = mutableListOf<Int>().apply { add(1) }
  val also = (ArrayList<Int>()).also { it.add(1) }
  val ran = run { mutableListOf<Int>() }
  val empty = run { }
  val referenced = run(::items)
  val bareApply = apply { add(1) }
  val mapped = mutableListOf<Int>().map { it }
  val called = (factory())()
  val deep = run { run { run { run { run { mutableListOf<Int>() } } } } }
  val text = "text"
  val aliased = makeMap<Int, Int>()
  val labelled = made@ mutableListOf<Int>()
  val annotated = @Suppress("x") mutableListOf<Int>()
  val getter = Vault.list
  val laziness by other { mutableListOf<Int>() }
  val nothing by lazy(::items)
}

open class Guarded {
  protected var watched = 1
    get() = field + 1

  var shown = 1
    protected set(value) {
      field = value
    }
}
