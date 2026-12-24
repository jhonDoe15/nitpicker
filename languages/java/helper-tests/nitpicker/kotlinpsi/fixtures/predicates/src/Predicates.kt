package shop

class Order(var state: Int, val kind: String) {
  val open = state == 1 || state == 2
  var last = false

  init {
    last = state == 1 || state == 2
    (state == 1 || state == 2) = last
  }

  fun chains(other: Order): Boolean {
    val closed = state != 3 && (state != 4 && this.state != 5)
    val same = other.kind === "a" || (other).kind == "b"
    val mixed = state == 1 || state > 2
    val called = state == 1 || other.load().state == 2
    val negated = !(state == 1 || state == 2)
    val minus = -(state in setOf(1, 2))
    last = state == 6 || state == 7
    last += state == 6 || state == 7
    (state == 6 || state == 7) == last
    state == 8 || state == 9
    items.filter { it.state == 1 || it.state == 2 }
    items.filter {
      it.state == 1 || it.state == 2
      true
    }
    if (state == 1 || state == 2) println(1)
    val chosen = if (state == 1 || state == 2) 1 else 2
    val branch = if (last) state in setOf(1, 2) else false
    while (state == 1 || state == 2) tick()
    val logical = last && (state == 1 || state == 2)
    if (state == 1 || state == 2) return true else return false
    return state == 1 || state == 2
  }

  fun member() = state in setOf(1, 2)

  fun members(): Boolean {
    val outside = state !in listOf(1, 2)
    val java = state in java.util.Set.of(1, 2)
    val plain = state in items
    val range = state in 1..2
    val field = state in this.items
    val other = state in load(1)
    val contained = setOf(1, 2).contains(state)
    val many = setOf(1, 2).contains(state, 1)
    val not = items.contains(state)
    val size = setOf(1, 2).size
    val parsed = setOf(1, 2).parse(state)
    return (state) in (setOf(1, load()))
  }

  fun tables(): Boolean {
    val known = when (state) {
      1, 2 -> true
      (3) -> (true)
      else -> false
    }
    val reversed = when (state) {
      1 -> { false }
      else -> true
    }
    val open = when {
      last -> true
      else -> false
    }
    val named = when (val now = state) {
      1 -> true
      else -> false
    }
    val none = when (state) {}
    val partial = when (state) {
      1 -> true
      2 -> false
    }
    val numbers = when (state) {
      1 -> 1
      else -> 0
    }
    val spread = when (state) {
      in 1..2 -> true
      else -> false
    }
    val uneven = when (state) {
      1 -> true
      2 -> false
      else -> false
    }
    val longer = when (state) {
      1 -> { tick(); true }
      else -> false
    }
    val calls = when (state) {
      1 -> load()
      else -> false
    }
    when (state) {
      1 -> return true
      2 -> { return true }
      else -> return false
    }
    when (state) {
      1 -> true
      else -> return false
    }
    when (state) {
      1 -> return
      else -> return false
    }
    run {
      when (state) {
        1 -> return@run true
        else -> return@run false
      }
    }
  }
}

val outside = state == 1 || state == 2
val wrapped = run { val inner = state == 1 || state == 2; inner }

fun chosen(state: Int) = if (state == 1 || state == 2) 1 else 2
