package rules;

public class Answers {
  public boolean arrows(Kind kind) {
    return switch (kind) {
      case BASIC, TRIAL -> true;
      case PLUS, PRO -> {
        yield (false);
      }
    };
  }

  public boolean labels(Kind kind) {
    switch (kind) {
      case BASIC:
      case TRIAL:
        return true;
      default: {
        return false;
      }
    }
  }

  public boolean partly(Kind kind) {
    return switch (kind) {
      case BASIC, TRIAL -> true;
      default -> kind.toString().isEmpty();
    };
  }

  public boolean refuses(Kind kind) {
    switch (kind) {
      case BASIC, TRIAL:
        return true;
      default:
        kind.toString();
        return false;
    }
  }

  public boolean throwing(Kind kind) {
    return switch (kind) {
      case BASIC, TRIAL -> true;
      case PLUS -> false;
      default -> throw new IllegalStateException();
    };
  }

  public boolean idle(Kind kind) {
    switch (kind) {
      case BASIC, TRIAL:
        return true;
      case PLUS:
        break;
      case PRO: {
      }
      default:
        throw new IllegalStateException();
    }
    return false;
  }

  public void works(Kind kind) {
    switch (kind) {
      case BASIC, TRIAL -> kind.toString();
      default -> {}
    }
  }
}
