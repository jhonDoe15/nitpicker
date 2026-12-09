package shapes;

class Shapes {
    int area(int side) {
        return side * side;
    }

    @Deprecated
    String name() {
        return "square";
    }
}
