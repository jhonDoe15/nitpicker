package rules;

public class Plans {
  public String price(Kind kind) {
    if (kind == Kind.BASIC || kind == Kind.TRIAL) {
      return "free";
    }
    return "paid";
  }

  public String sales(Kind kind) {
    return switch (kind) {
      case PLUS, PRO -> "yearly";
      default -> "none";
    };
  }
}
