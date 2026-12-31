package p;

class Closed {
  boolean quiet(Item left, Item right) {
    try (AutoCloseable held = open()) {
      held.toString();
    } catch (Exception e) {
      return false;
    }
    return left == right;
  }

  boolean assigning(Item left, Item right) {
    Item seen = null;
    try (AutoCloseable held = open()) {
      seen = left;
    } catch (Exception e) {
      return false;
    }
    return seen == right;
  }

  AutoCloseable open() {
    return () -> {};
  }
}
