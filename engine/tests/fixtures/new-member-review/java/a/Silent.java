package a;

import a.Types.Branch;
import a.Types.Circle;
import a.Types.Leaf;
import a.Types.Node;
import a.Types.Shape;
import a.Types.Square;
import a.Types.Status;

class Silent {
    int plainNode(Node node) {
        if (node instanceof Leaf) {
            return 1;
        } else if (node instanceof Branch) {
            return 2;
        } else {
            return 0;
        }
    }

    int guardedOnly(Shape shape) {
        return switch (shape) {
            case Circle circle when circle.radius() > 1 -> 2;
            case Square square -> square.side();
            default -> 0;
        };
    }

    int alreadyNarrowed(Status status) {
        if ((status == Status.OPEN || status == Status.PAID) && ready()) {
            if (status == Status.OPEN) {
                return 1;
            }
            if (status == Status.PAID) {
                return 2;
            }
            return 0;
        }
        return 3;
    }

    Status kept(Status status) {
        if (status == Status.OPEN) {
            prepare();
        } else if (status == Status.PAID) {
            settle();
        }
        return status;
    }

    private boolean ready() {
        return true;
    }

    private void prepare() {}

    private void settle() {}
}
