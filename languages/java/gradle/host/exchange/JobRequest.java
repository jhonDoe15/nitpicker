package nitpicker.host.exchange;

import java.util.List;

public record JobRequest(
    String kind,
    String loading,
    String target,
    String directory,
    String paths,
    List<String> arguments) {
  private static final int KIND = 0;
  private static final int LOADING = 1;
  private static final int TARGET = 2;
  private static final int DIRECTORY = 3;
  private static final int PATHS = 4;
  private static final int FIRST_ARGUMENT = 5;

  public static JobRequest of(List<String> frames) {
    return new JobRequest(
        frames.get(KIND),
        frames.get(LOADING),
        frames.get(TARGET),
        frames.get(DIRECTORY),
        frames.get(PATHS),
        List.copyOf(frames.subList(FIRST_ARGUMENT, frames.size())));
  }
}
