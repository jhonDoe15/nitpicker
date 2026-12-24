package nitpicker.errorprone.flags;

import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Set;
import nitpicker.errorprone.arguments.ArgumentsFile;

public record PluginFlags(Checks checks, List<String> packages, Set<Trait> traits) {
  public enum Trait {
    TEST,
    LOMBOK_UNSUPPRESSED,
    IMMUTABLE_IN_REACH
  }

  private static final String LEVEL = "-Xep:";
  private static final String OFF = ":OFF";
  private static final String WARN = ":WARN";
  private static final List<String> NULLAWAY_OPTIONS =
      List.of(
          "ExcludedFieldAnnotations", "ExternalInitAnnotations", "CustomInitializerAnnotations");

  public String argument(List<String> projectLines) {
    List<String> flags = new ArrayList<>(List.of("-Xplugin:ErrorProne", "-XepAllErrorsAsWarnings"));
    if (!traits.contains(Trait.IMMUTABLE_IN_REACH)) {
      flags.add(off("Immutable"));
    }
    if (traits.contains(Trait.TEST)) {
      flags.add("-XepCompilingTestOnlyCode");
    }
    flags.addAll(checks.names("enable").stream().map(PluginFlags::warn).toList());
    flags.addAll(turnedOff());
    if (!packages.isEmpty()) {
      flags.add("-XepOpt:CheckReturnValue:Packages=" + String.join(",", packages));
    }
    flags.addAll(nullAway());
    flags.addAll(ArgumentsFile.values(projectLines, ArgumentsFile.PROJECT_FLAG).toList());
    return String.join(" ", flags);
  }

  public static String onlyCrashed(String plugin, Collection<CrashSite> crashed) {
    List<String> flags = new ArrayList<>();
    List<String> excluded = new ArrayList<>();
    for (String flag : plugin.split(" ", -1)) {
      if (flag.startsWith(Exclusions.FLAG)) {
        excluded.add(flag.substring(Exclusions.FLAG.length()));
      } else if (!flag.startsWith(LEVEL)) {
        flags.add(flag);
      }
    }
    flags.add("-XepDisableAllChecks");
    flags.addAll(crashed.stream().map(CrashSite::check).distinct().map(PluginFlags::warn).toList());
    excluded.addAll(
        crashed.stream().map(CrashSite::file).map(Exclusions::pathPattern).distinct().toList());
    flags.add(Exclusions.FLAG + Exclusions.anyOf(excluded));
    return String.join(" ", flags);
  }

  public static String withoutCrashed(String plugin, Collection<CrashSite> crashed) {
    List<String> flags = new ArrayList<>(List.of(plugin));
    flags.addAll(crashed.stream().map(CrashSite::check).distinct().map(PluginFlags::off).toList());
    return String.join(" ", flags);
  }

  private List<String> turnedOff() {
    List<String> names = new ArrayList<>(checks.names("disable"));
    if (traits.contains(Trait.TEST)) {
      names.addAll(checks.names("testOff"));
    }
    if (traits.contains(Trait.LOMBOK_UNSUPPRESSED)) {
      names.addAll(checks.names("lombokUnsuppressedOff"));
    }
    return names.stream().map(PluginFlags::off).toList();
  }

  private List<String> nullAway() {
    if (traits.contains(Trait.TEST) || packages.isEmpty()) {
      return List.of(off("NullAway"));
    }
    List<String> flags = new ArrayList<>(List.of(warn("NullAway")));
    flags.add("-XepOpt:NullAway:AnnotatedPackages=" + String.join(",", packages));
    for (String option : NULLAWAY_OPTIONS) {
      List<String> names = checks.names(option);
      if (!names.isEmpty()) {
        flags.add("-XepOpt:NullAway:" + option + "=" + String.join(",", names));
      }
    }
    return flags;
  }

  private static String off(String check) {
    return LEVEL + check + OFF;
  }

  private static String warn(String check) {
    return LEVEL + check + WARN;
  }
}
