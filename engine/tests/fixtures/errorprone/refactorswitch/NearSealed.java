package refactorswitch;

import refactorswitch.Patterns.Circle;
import refactorswitch.Patterns.Shape;
import refactorswitch.Patterns.Square;

/** A switch over a sealed type with no default cannot complete normally by itself, but Error Prone does not see it so. */
final class NearSealed {
  int sealedReturn(Shape shape) {
    switch (shape) {
      case Circle circle -> {
        return circle.radius();
      }
      case Square square -> {
        return square.side();
      }
    }
  }
}
