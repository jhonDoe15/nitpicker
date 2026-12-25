package a;

import a.Types.Circle;
import a.Types.Command;
import a.Types.Order;
import a.Types.Shape;
import a.Types.Square;
import a.Types.Start;
import a.Types.Status;
import a.Types.Stop;

class Reported {
    private int started;

    String elseBranch(Order order) {
        if (order.status() == Status.OPEN) {
            return "Open";
        } else if (order.status() == Status.PAID) {
            return "Paid";
        } else { // falls here
            return "";
        }
    }

    int earlyReturns(Status status) {
        if (status == null) {
            return -1;
        }
        if (status == Status.OPEN) {
            return 1;
        }
        if (Status.PAID == status) {
            return 2;
        }
        return 0; // falls here
    }

    String byEquals(Status status) {
        if (Status.OPEN.equals(status)) {
            return "Open";
        } else if (status.equals(Status.PAID)) {
            return "Paid";
        }
        return ""; // falls here
    }

    String conditional(Status status) {
        return status == Status.OPEN
            ? "blue"
            : status == Status.PAID
                ? "green"
                : "grey"; // falls here
    }

    void noElse(Command command) {
        if (command instanceof Start start) { // falls here
            started = start.at();
        } else if (command instanceof Stop) {
            started = 0;
        }
    }

    int sealedSwitch(Shape shape) {
        return switch (shape) {
            case Circle circle -> circle.radius();
            case Square square -> square.side();
            default -> 0; // falls here
        };
    }

    int sealedChain(Shape shape) {
        if (shape instanceof Circle circle) {
            return circle.radius();
        }
        if (shape instanceof Square) {
            return ((Square) shape).side();
        }
        return 0; // falls here
    }

    String textHoldsTheName(Status c) {
        switch (c) {
            case OPEN:
                return "a";
            case PAID:
                return "b";
            default: // falls here
                return "c";
        }
    }
}
