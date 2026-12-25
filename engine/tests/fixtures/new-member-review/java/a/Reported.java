package a;

import a.Types.Circle;
import a.Types.Shape;
import a.Types.Square;
import a.Types.Status;
import java.util.Objects;

class Reported {
    String equalsEitherWay(Status status) {
        if (Objects.equals(status, Status.OPEN)) {
            return "Open";
        } else if (Objects.equals(Status.PAID, status)) {
            return "Paid";
        } else { // falls here
            return "";
        }
    }

    int recordsInIfs(Shape shape) {
        if (shape instanceof Circle(int radius)) {
            return radius;
        } else if (shape instanceof Square(int side)) {
            return side;
        } else { // falls here
            return 0;
        }
    }

    int recordsInCases(Shape shape) {
        return switch (shape) {
            case Circle(int radius) -> radius;
            case Square(int side) -> side;
            default -> 0; // falls here
        };
    }

    int guardedAndPlain(Shape shape) {
        return switch (shape) {
            case Circle circle when circle.radius() > 1 -> 2;
            case Circle circle -> 1;
            case Square square -> square.side();
            default -> 0; // falls here
        };
    }

    int bracketed(Status status) {
        return status == Status.OPEN ? 1 : (status == Status.PAID ? 2 : 0); // falls here
    }
}
