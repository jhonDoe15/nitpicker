package nitpicker.errorprone.jobs;

import java.io.IOException;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;
import nitpicker.errorprone.sources.LombokConfig;
import nitpicker.errorprone.sources.Slices;

record Part(List<String> files, boolean unsuppressed, int slice, int slices) {
  static List<Part> of(List<String> sources, int workers) throws IOException {
    Set<String> unsuppressed = new LinkedHashSet<>(LombokConfig.unsuppressed(sources));
    List<Part> parts = new ArrayList<>();
    for (boolean lombok : List.of(false, true)) {
      List<String> group =
          sources.stream().filter(source -> unsuppressed.contains(source) == lombok).toList();
      List<List<String>> slices = group.isEmpty() ? List.of() : Slices.of(group, workers);
      for (int slice = 0; slice < slices.size(); slice++) {
        parts.add(new Part(slices.get(slice), lombok, slice, slices.size()));
      }
    }
    return parts;
  }

  String folder() {
    return (unsuppressed ? "lombok-" : "slice-") + slice;
  }

  String patchSuffix() {
    return (unsuppressed ? "-lombok" : "") + (slices > 1 ? "-" + slice : "");
  }
}
