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

    sealed interface Command permits
        Move, // added
        Start,
        Stop {}

    record Move(int to) implements Command {} // added

    record Start(int at) implements Command {}

    record Stop() implements Command {}

    interface Plugin {}

    record Third() implements Plugin {} // added

    record First() implements Plugin {}

    record Second() implements Plugin {}

    record Order(Status status, int total) {}
}
