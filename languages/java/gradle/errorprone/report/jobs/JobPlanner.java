package nitpicker.errorprone.jobs;

import java.io.*;
import java.util.*;
import nitpicker.errorprone.arguments.*;
import nitpicker.errorprone.flags.*;
import nitpicker.errorprone.sources.*;

public record JobPlanner(Checks checks, FixChecks fixChecks, int workers) {
  public List<Job> jobs(ArgumentsFile arguments) throws IOException {
    Optional<ArgumentsFile> whole = arguments.whole();
    return jobs(arguments, whole.isEmpty() ? List.of() : jobs(whole.get(), List.of()));
  }

  private List<Job> jobs(ArgumentsFile arguments, List<Job> whole) throws IOException {
    List<String> options = JavacOptions.of(arguments.head(), arguments.sources());
    SourceSet sourceSet =
        new SourceSet(
            arguments,
            fixChecks.addedTo(options, arguments),
            arguments.narrowed() || ImmutableReach.within(options, arguments.sources()));
    List<Part> parts = Part.of(arguments.sources(), workers);
    List<Job> jobs = new ArrayList<>();
    for (Part part : parts) {
      List<String> own = sourceSet.options(part, parts.size() > 1);
      own.add(sourceSet.plugin(part, checks));
      jobs.add(new Job(arguments.file(), own, part.files(), Slices.bytes(part.files()), whole));
    }
    return jobs;
  }
}
