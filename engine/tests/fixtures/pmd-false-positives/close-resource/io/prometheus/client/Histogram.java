package io.prometheus.client;

public class Histogram {
  public Timer startTimer() { return new Timer(); }

  public static class Timer implements java.io.Closeable {
    public double observeDuration() { return 0; }
    @Override public void close() {}
  }
}
