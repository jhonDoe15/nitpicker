package nitpicker.designfacts.scope;

public final class Nesting {
  private int closures;
  private int conditions;

  public int closures() {
    return closures;
  }

  public boolean insideClosure() {
    return closures > 0;
  }

  public boolean insideCondition() {
    return conditions > 0;
  }

  public void enterClosure() {
    closures++;
  }

  public void leaveClosure() {
    closures--;
  }

  public void enterCondition() {
    conditions++;
  }

  public void leaveCondition() {
    conditions--;
  }
}
