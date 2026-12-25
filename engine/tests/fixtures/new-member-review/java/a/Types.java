package a;

class Types {
    enum Status {
        HELD, // added
        OPEN,
        PAID
    }

    sealed interface Shape {}

    record Oval(int wide) implements Shape {} // added

    record Circle(int radius) implements Shape {}

    record Square(int side) implements Shape {}

    static sealed class Node permits Twig, Leaf, Branch {}

    static final class Twig extends Node {} // added

    static final class Leaf extends Node {}

    static final class Branch extends Node {}

    record Order(Status status, int total) {}
}
