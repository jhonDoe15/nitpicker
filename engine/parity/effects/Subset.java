package nitpicker.effects;

import java.io.IOException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Collectors;
import nitpicker.effects.auth.HandlerAuth;
import nitpicker.effects.classes.ClassIndex;
import nitpicker.effects.classes.ClassPath;
import nitpicker.effects.deleted.InMemory;
import nitpicker.effects.deleted.QueryFilter;
import nitpicker.effects.deleted.SoftDelete;
import nitpicker.effects.flow.Lambdas;
import nitpicker.effects.flow.Loop;
import nitpicker.effects.flow.MethodFlow;
import nitpicker.effects.flow.Program;
import nitpicker.effects.futures.AsyncBlocking;
import nitpicker.effects.graphql.GraphqlFields;
import nitpicker.effects.graphql.Schema;
import nitpicker.effects.jobs.JobLoops;
import nitpicker.effects.jpa.Entities;
import nitpicker.effects.kinds.Summaries;
import nitpicker.effects.races.CheckThenWrite;
import nitpicker.effects.reactive.ReactiveLookups;
import nitpicker.effects.retries.StaleRetry;
import nitpicker.effects.rows.Projections;
import nitpicker.effects.rows.SetBasedUpdates;
import nitpicker.effects.rules.AccumulatorCopy;
import nitpicker.effects.rules.DualWrite;
import nitpicker.effects.rules.HeldScope;
import nitpicker.effects.rules.LazyRelation;
import nitpicker.effects.rules.LoopIo;
import nitpicker.effects.rules.RetryWrite;
import nitpicker.effects.scopes.Scopes;
import org.objectweb.asm.tree.AbstractInsnNode;
import org.objectweb.asm.tree.MethodInsnNode;
import org.objectweb.asm.tree.analysis.SourceValue;

/**
 * The Java pass limited to the rules the engine has, for comparing the two: {@code Subset <output.json>
 * <input.txt> [<dump.txt>]}. It does what {@code Effects.main} does, runs the summaries and then only the rules
 * listed in {@code RULES}, in the order of {@code Effects.run}, and can print the debug dump of the flow facts
 * that {@code nitpicker-engine effects --dump} prints. Add a rule here when the engine gets it.
 * Compile it next to the pass (languages/java/gradle/effects) with the ASM jars on the class path.
 */
public final class Subset {
  private Subset() {}

  public static void main(String[] args) throws Exception {
    List<String> mainDirectories = new ArrayList<>();
    List<String> classPath = new ArrayList<>();
    List<String> dependencies = new ArrayList<>();
    List<String> resources = new ArrayList<>();
    Map<String, String> options = new HashMap<>();
    for (String line : Files.readAllLines(Path.of(args[1]), StandardCharsets.UTF_8)) {
      int space = line.indexOf(' ');
      if (space < 0) {
        continue;
      }
      String value = line.substring(space + 1);
      switch (line.substring(0, space)) {
        case "main" -> mainDirectories.add(value);
        case "classpath" -> classPath.add(value);
        case "dependency" -> dependencies.add(value);
        case "resources" -> resources.add(value);
        case "option" -> options.put(value.split("=", 2)[0], value.contains("=") ? value.split("=", 2)[1] : "");
        default -> { }
      }
    }
    List<String> lookup = new ArrayList<>(mainDirectories);
    lookup.addAll(classPath);
    lookup.addAll(dependencies);
    Report report = new Report();
    Method load = Effects.class.getDeclaredMethod("load", ClassIndex.class, Path.class, Report.class, boolean.class);
    load.setAccessible(true);
    try (ClassPath path = new ClassPath(lookup)) {
      ClassIndex index = new ClassIndex(path);
      for (String directory : mainDirectories) {
        load.invoke(null, index, Path.of(directory), report, false);
      }
      for (String dependency : dependencies) {
        load.invoke(null, index, Path.of(dependency), report, true);
      }
      long seconds = 0;
      try {
        seconds = Long.parseLong(options.getOrDefault("timeBudgetSeconds", "0").trim());
      } catch (NumberFormatException unreadable) {
        seconds = 0;
      }
      Budget.begin(seconds);
      List<String> schemaRoots = new ArrayList<>(mainDirectories);
      schemaRoots.addAll(resources);
      Set<String> listTypes = Schema.listTypes(schemaRoots);
      Program program = new Program(index);
      new CheckThenWrite(program, report).run();
      Summaries summaries = new Summaries(program);
      summaries.compute();
      program.io((flow, at) -> flow.insns[at] instanceof MethodInsnNode call
          && summaries.kind(call.owner, call.name, call.desc) != null);
      new LoopIo(program, summaries, report).run();
      new AccumulatorCopy(program, report).run();
      new GraphqlFields(program, summaries, listTypes, report).run();
      int batchFetchSize = 0;
      try {
        batchFetchSize = Integer.parseInt(options.getOrDefault("batchFetchSize", "0").trim());
      } catch (NumberFormatException unreadable) {
        batchFetchSize = 0;
      }
      Entities entities = new Entities(program.index, batchFetchSize > 1);
      new LazyRelation(program, entities, report).run();
      new ReactiveLookups(program, summaries, report).run();
      Scopes scopes = new Scopes(program);
      new HeldScope(program, summaries, scopes, report).run();
      new RetryWrite(program, scopes, report).run();
      new DualWrite(program, report).run();
      new SetBasedUpdates(program, scopes, report).run();
      new Projections(program, report).run();
      new StaleRetry(program, summaries, report).run();
      new AsyncBlocking(program, summaries, report).run();
      new JobLoops(program, summaries, report).run();
      SoftDelete soft = new SoftDelete(program.index);
      QueryFilter filter = new QueryFilter(program, soft, report);
      filter.run();
      new InMemory(program, soft, entities, filter.reported(), report).run();
      new HandlerAuth(program, report).run();
      report.unreadableLibraries(index.unreadable());
      int[] supertypes = index.supertypeCoverage();
      report.note("unresolved", Map.of("supertypes", supertypes[0], "total", supertypes[1]));
      report.note("degraded", Map.of("oversizedMethods", Budget.oversizedMethods(),
          "timeBudgetExceeded", Budget.expired()));
      Files.writeString(Path.of(args[0]), report.toJson(), StandardCharsets.UTF_8);
      if (args.length > 2) {
        Files.writeString(Path.of(args[2]), dump(program, summaries), StandardCharsets.UTF_8);
      }
    }
  }

  private static String dump(Program program, Summaries summaries) {
    StringBuilder out = new StringBuilder();
    for (MethodFlow flow : program.all()) {
      String owner = flow.owner.name;
      out.append("M ").append(owner).append('.').append(flow.method.name).append(flow.method.desc)
          .append(" ext=").append(flow.external ? 1 : 0).append(" name=").append(flow.name)
          .append(" file=").append(flow.file).append(" analyzed=").append(flow.analyzed() ? 1 : 0).append('\n');
      for (Loop loop : program.loops(flow)) {
        String attempts = loop.attempts().stream().map(range -> range[0] + "-" + range[1])
            .collect(Collectors.joining(","));
        out.append(" L ").append(loop.start()).append(' ').append(loop.end()).append(' ')
            .append(loop.paging() ? 1 : 0).append(' ').append(attempts).append('\n');
      }
      for (Lambdas.Use use : program.lambdas(flow)) {
        String reference = use.reference() == null ? "-"
            : Program.key(use.reference().getOwner(), use.reference().getName(), use.reference().getDesc());
        String bodies = use.bodies().stream()
            .map(body -> Program.key(body.owner.name, body.method.name, body.method.desc))
            .collect(Collectors.joining(","));
        out.append(" U ").append(use.index()).append(' ').append(reference).append(" [").append(bodies).append("] ")
            .append(use.consumer()).append(' ').append(use.argument()).append(' ').append(use.captured())
            .append('\n');
      }
      for (Map.Entry<String, List<String>> sum : summaries.of(owner, flow.method.name, flow.method.desc)
          .entrySet()) {
        out.append(" S ").append(sum.getKey()).append(' ').append(String.join(">", sum.getValue())).append('\n');
      }
      for (int index = 0; index < flow.insns.length; index++) {
        if (flow.insns[index] instanceof MethodInsnNode) {
          out.append(" O ").append(index).append(' ').append(flow.operands(index).stream()
              .map(value -> producers(flow, value)).collect(Collectors.joining("|"))).append('\n');
        }
      }
    }
    return out.toString();
  }

  /** The producers in ASM's order for one or two of them; three or more are in a hash set and are sorted. */
  private static String producers(MethodFlow flow, SourceValue value) {
    List<Integer> found = new ArrayList<>();
    for (AbstractInsnNode insn : value.insns) {
      found.add(flow.index(insn));
    }
    if (found.size() > 2) {
      found.sort(null);
    }
    return found.stream().map(String::valueOf).collect(Collectors.joining(","));
  }
}
