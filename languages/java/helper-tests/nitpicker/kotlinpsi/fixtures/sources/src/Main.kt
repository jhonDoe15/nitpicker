package shop

class Main {
  fun total(items: List<Int>): Int {
    require(items.isNotEmpty())
    return items.sum()
  }
}
