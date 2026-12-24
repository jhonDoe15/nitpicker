package order;

public class Order {
  private int weight;
  private int size;
  private double share;
  private String label;
  private boolean open;
  private Stage stage;

  public int numbers() {
    if (weight == -1) {
      return 1;
    } else if (weight == +1) {
      return 2;
    } else if (weight == -size) {
      return 3;
    } else if (weight == -'a') {
      return 4;
    } else if (weight == size) {
      return 5;
    }
    return 0;
  }

  public int notConstants() {
    if (label == null) {
      return 1;
    }
    if (open == true) {
      return 2;
    }
    return weight == size ? 3 : 4;
  }

  public boolean negative() {
    return share == -1.5 || share == - 2;
  }

  public int brokenRun() {
    if (weight == 1) {
      return 1;
    } else if (size > 2) {
      return 2;
    } else if (weight == 3) {
      return 3;
    }
    return 0;
  }

  public boolean mixedSubjects(Order other) {
    return other.weight == 1 || weight == 2;
  }

  public boolean bareEquals(String text) {
    if (equals(text)) {
      return true;
    }
    if (label.startsWith("a")) {
      return false;
    }
    return matches(text) || label.equals("a");
  }

  public boolean matches(String text) {
    return text.isEmpty();
  }

  public int stages(Order other) {
    if (stage == Stage.FIRST) {
      return 1;
    } else if (stage == other.stage) {
      return 2;
    } else if (stage == Turn.SENT) {
      return 3;
    }
    return 0;
  }

  public int labels() {
    return switch (label) {
      case null -> 0;
      case "a" -> 1;
      default -> 2;
    };
  }

  public int trailing() {
    switch (stage) {
      case PACKED:
        return 1;
      case SENT:
    }
    return 0;
  }

  public int hiddenName() {
    int SENT = 1;
    return switch (stage) {
      case SENT -> SENT;
      default -> 0;
    };
  }

  public int unknownName() {
    return switch (stage) {
      case LOST -> 1;
      default -> 0;
    };
  }

  public int patterns() {
    return switch (stage) {
      case PACKED -> 0;
      case Stage other -> 1;
    };
  }
}
