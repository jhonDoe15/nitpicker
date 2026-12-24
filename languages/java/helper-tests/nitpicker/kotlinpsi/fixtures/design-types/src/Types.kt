package types

class Node(val left: Node?, var right: Node) {
  val label = "node"
  val size get() = 1
  val self = this
  val deep = left!!.right
  val loop = loop
  val lazily by lazy { Node(null, this) }
  val made: Node get() = this

  fun next() = right
  fun last(): Node = right
  fun block() { }
  fun again() = again()
  fun unknown(): Mystery = mystery()

  fun walk(other: Any, flag: Boolean, vararg many: Node) {
    next().next()
    last().next()
    block().next()
    again().next()
    unknown().next()
    (other as Node).next()
    (left ?: right).next()
    (other ?: right).next()
    (mystery() ?: right).next()
    (flag && flag).next()
    left!!.next()
    flag++.next()
    right.(left).next()
    nowhere.next()
    (Tree.Branch ?: right).next()
    (Tree.Hollow ?: right).next()
    val tree = Tree
    val plain = Plain
    tree.next()
    plain.next()
    val branch = Tree.Branch
    val hollow = Tree.Hollow
    val leaf = Tree.Leaf
    branch.next()
    hollow.next()
    leaf.next()
    this.next()
    this@Node.next()
    this@Nowhere.next()
    self.next()
    deep.next()
    loop.next()
    lazily.next()
    made.next()
    size.next()
    label.next()
    "text".next()
    1.next()
    -1.next()
    right.right.next()
    right.nothing.next()
    right.(left)
    right?.right?.next()
    Node(null, right).next()
    Tree.root.next()
    Tree.Branch.root.next()
    Tree.Branch.next()
    Tree.Leaf.next()
    Tree.Leaf.Bud.next()
    Tree.nowhere.next()
    types.Tree.root.next()
    types.Tree.next()
    Season.SPRING.next()
    Season.SPRING.months()
    Tree.next()
    Season.next()
    Plain.next()
    other.next()
    many.next()
    walk(1, 1.0)
    walk(1, true)
    walk('c', true)
    if (flag) right.next()
    val first = right
    val typed: Node = make()
    val delegated by lazy { right }
    val circular = circular
    var later: Node
    first.next()
    typed.next()
    delegated.next()
    circular.next()
    later.next()
    val (a, b) = right
    a.next()
  }

  inner class Inner {
    fun up() {
      this@Node.next()
      this.next()
      this@Inner.next()
    }
  }

  class Static {
    fun up() {
      this@Node.next()
      next()
    }
  }
}

class Plain

object Tree {
  val root = Node(null, Node())

  fun next() = root

  object Branch {
    val root = Tree.root

    fun next() = root
  }

  class Hollow

  class Leaf {
    companion object Bud {
      fun next() = root
    }
  }
}

enum class Season {
  SPRING;

  fun months() = 3
}

fun Node.outside(flag: Boolean) {
  this.next()
  this@outside.next()
  this@elsewhere.next()
  run { this.next() }
  apply { this.next() }
  listOf(1).map { this.next() }
}

fun Mystery.lost() {
  this.next()
}

val anonymous = object : Node() {
  fun inside() {
    this.next()
    next()
  }
}
