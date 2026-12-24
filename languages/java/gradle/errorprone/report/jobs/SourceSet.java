package nitpicker.errorprone.jobs;

import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.EnumSet;
import java.util.List;
import java.util.Optional;
import java.util.Set;
import nitpicker.errorprone.arguments.ArgumentsFile;
import nitpicker.errorprone.arguments.Options;
import nitpicker.errorprone.flags.Checks;
import nitpicker.errorprone.flags.Exclusions;
import nitpicker.errorprone.flags.PluginFlags;
import nitpicker.errorprone.sources.OwnPackages;

public record SourceSet(ArgumentsFile arguments, List<String> options, boolean immutableInReach) {
  List<String> options(Part part, boolean amongOthers) throws IOException {
    List<String> own = amongOthers ? ownOutput(options, part.folder()) : new ArrayList<>(options);
    if (!arguments.narrowed() && part.files().size() == arguments.sources().size()) {
      return own;
    }
    String classes = arguments.ownClasses();
    if (own.contains(Options.CLASSPATH)) {
      return Options.replaced(own, Options.CLASSPATH, path -> path + File.pathSeparator + classes);
    }
    own.addAll(List.of(Options.CLASSPATH, classes));
    return own;
  }

  String plugin(Part part, Checks checks) throws IOException {
    Set<PluginFlags.Trait> traits = EnumSet.noneOf(PluginFlags.Trait.class);
    if (arguments.head().contains(ArgumentsFile.TEST_ONLY)) {
      traits.add(PluginFlags.Trait.TEST);
    }
    if (part.unsuppressed()) {
      traits.add(PluginFlags.Trait.LOMBOK_UNSUPPRESSED);
    }
    if (immutableInReach) {
      traits.add(PluginFlags.Trait.IMMUTABLE_IN_REACH);
    }
    return new PluginFlags(checks, OwnPackages.under(arguments.ownClasses()), traits)
        .argument(Exclusions.projectLines(arguments.head(), patchDirectory(part)));
  }

  private String patchDirectory(Part part) {
    String file = arguments.file().toAbsolutePath().normalize().toString();
    return Integer.toHexString(file.hashCode()) + part.patchSuffix();
  }

  public static List<String> ownOutput(List<String> options, String job) throws IOException {
    List<String> own = new ArrayList<>(options);
    for (String flag : List.of("-d", "-s")) {
      Optional<String> folder = Options.value(own, flag);
      if (folder.isPresent()) {
        String output = Files.createDirectories(Path.of(folder.get(), job)).toString();
        own = Options.replaced(own, flag, shared -> output);
      }
    }
    return own;
  }
}
