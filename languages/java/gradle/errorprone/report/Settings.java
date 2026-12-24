package nitpicker.errorprone;

record Settings(int workers, long deadline, String toolPath) {
  static final String SKIPPED = "errorprone-skipped.txt";
  private static final long MILLIS_PER_MINUTE = 60_000;

  Settings {
    workers = Math.max(1, workers);
  }

  static String skipReason(long started) {
    long minutes = Math.max(1, (System.currentTimeMillis() - started) / MILLIS_PER_MINUTE);
    return "it was stopped after "
        + minutes
        + (minutes == 1 ? " minute" : " minutes")
        + ", at the time limit of the run; NITPICKER_MAVEN_TIMEOUT_MINUTES or"
        + " NITPICKER_GRADLE_TIMEOUT_MINUTES give it more time\n";
  }
}
