package p;

public class Thing {
  public static Builder newBuilder() { return new Builder(); }
  public Builder toBuilder() { return new Builder(); }
  public static class Builder {
    public Builder a(int x) { return this; }
    public Builder s(String x) { return this; }
    public Thing build() { return new Thing(); }
    public Thing buildPartial() { return new Thing(); }
    public Thing make() { return new Thing(); }
  }
}
