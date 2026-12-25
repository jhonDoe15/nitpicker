package a;

import a.Types.Circle;
import a.Types.Command;
import a.Types.First;
import a.Types.Order;
import a.Types.Plugin;
import a.Types.Second;
import a.Types.Shape;
import a.Types.Square;
import a.Types.Start;
import a.Types.Status;
import a.Types.Stop;

class Silent {
    String oneAgainstTheRest(Order order) {
        return order.status() == Status.OPEN ? "blue" : "grey";
    }

    int throwsAtTheEnd(Status status) {
        if (status == Status.OPEN) {
            return 1;
        } else if (status == Status.PAID) {
            return 2;
        }
        throw new IllegalArgumentException("unknown status");
    }

    int sealedThrows(Shape shape) {
        return switch (shape) {
            case Circle circle -> circle.radius();
            case Square square -> square.side();
            default -> throw new IllegalArgumentException("unknown shape");
        };
    }

    String usesTheValue(Status status) {
        if (status == Status.OPEN) {
            return "Open order";
        }
        if (status == Status.PAID) {
            return "Paid order";
        }
        return status.name();
    }

    int openSet(Plugin plugin) {
        if (plugin instanceof First) {
            return 1;
        } else if (plugin instanceof Second) {
            return 2;
        }
        return 0;
    }

    int moreConditions(Command command) {
        if (command instanceof Start start && start.at() > 0) {
            return 1;
        } else if (command instanceof Stop) {
            return 2;
        }
        return 0;
    }

    int twoValues(Order first, Order second) {
        if (first.status() == Status.OPEN) {
            return 1;
        }
        if (second.status() == Status.PAID) {
            return 2;
        }
        return 0;
    }

    int goesOnForAll(Order order) {
        int extra = 0;
        if (order.status() == Status.OPEN) {
            extra += 1;
        }
        if (order.status() == Status.PAID) {
            extra += 2;
        }
        return order.total() + extra;
    }
}
