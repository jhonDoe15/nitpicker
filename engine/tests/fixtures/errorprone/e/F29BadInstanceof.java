package e;

import java.util.ArrayList;
import java.util.List;

class F29BadInstanceof {
    interface Shape {}

    record Circle(String label) implements Shape {}

    static class Square implements Shape {}

    private final Square cached = new Square();

    boolean parameter(Square square) {
        return square instanceof Shape;
    }

    boolean afterNullCheck(Square square) {
        if (square != null) {
            return square instanceof Square;
        }
        return false;
    }

    boolean self() {
        return this instanceof F29BadInstanceof;
    }

    boolean created() {
        return new Square() instanceof Shape;
    }

    boolean field() {
        return cached instanceof Shape;
    }

    boolean negated(Square square) {
        return !(square instanceof Shape);
    }

    String branch(Square square) {
        if (square instanceof Shape) {
            return "shape";
        }
        return "none";
    }

    boolean binding(Square square) {
        return square instanceof Shape shape && shape != null;
    }

    boolean recordPattern(Circle circle) {
        return circle instanceof Circle(String label);
    }

    boolean generic(ArrayList<String> items) {
        return items instanceof List<?>;
    }

    boolean notSubtype(Shape shape) {
        return shape instanceof Square;
    }
}
