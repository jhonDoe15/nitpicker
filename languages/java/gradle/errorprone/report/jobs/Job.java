package nitpicker.errorprone.jobs;

import java.nio.file.Path;
import java.util.List;

public record Job(
    Path argumentsFile, List<String> options, List<String> sources, long size, List<Job> whole) {}
