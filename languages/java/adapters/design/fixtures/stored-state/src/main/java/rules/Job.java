package rules;

public class Job extends Base {
  static final int LIMIT = 3;
  private boolean active;
  private int tries;

  public String getStatus() {
    return status;
  }

  public boolean active() {
    return tries > 0 && active;
  }

  public int size() {
    return tries + 1;
  }

  public int tries() {
    return tries;
  }
}
