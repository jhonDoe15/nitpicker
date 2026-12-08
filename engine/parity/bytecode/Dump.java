import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Enumeration;
import java.util.List;
import java.util.Map;
import java.util.function.Function;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ConstantDynamic;
import org.objectweb.asm.Handle;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.Type;
import org.objectweb.asm.tree.AbstractInsnNode;
import org.objectweb.asm.tree.AnnotationNode;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.FieldInsnNode;
import org.objectweb.asm.tree.FieldNode;
import org.objectweb.asm.tree.FrameNode;
import org.objectweb.asm.tree.IincInsnNode;
import org.objectweb.asm.tree.InnerClassNode;
import org.objectweb.asm.tree.InsnList;
import org.objectweb.asm.tree.IntInsnNode;
import org.objectweb.asm.tree.InvokeDynamicInsnNode;
import org.objectweb.asm.tree.JumpInsnNode;
import org.objectweb.asm.tree.LabelNode;
import org.objectweb.asm.tree.LdcInsnNode;
import org.objectweb.asm.tree.LineNumberNode;
import org.objectweb.asm.tree.LocalVariableNode;
import org.objectweb.asm.tree.LookupSwitchInsnNode;
import org.objectweb.asm.tree.MethodInsnNode;
import org.objectweb.asm.tree.MethodNode;
import org.objectweb.asm.tree.MultiANewArrayInsnNode;
import org.objectweb.asm.tree.ParameterNode;
import org.objectweb.asm.tree.TableSwitchInsnNode;
import org.objectweb.asm.tree.TryCatchBlockNode;
import org.objectweb.asm.tree.TypeInsnNode;
import org.objectweb.asm.tree.VarInsnNode;
import org.objectweb.asm.tree.analysis.Analyzer;
import org.objectweb.asm.tree.analysis.AnalyzerException;
import org.objectweb.asm.tree.analysis.BasicInterpreter;
import org.objectweb.asm.tree.analysis.BasicValue;
import org.objectweb.asm.tree.analysis.Frame;
import org.objectweb.asm.tree.analysis.Interpreter;
import org.objectweb.asm.tree.analysis.SourceInterpreter;
import org.objectweb.asm.tree.analysis.SourceValue;
import org.objectweb.asm.tree.analysis.Value;

/**
 * Prints what ASM's tree API and frame analysis give for every class of the inputs, in the text format of the
 * engine's {@code bytecode-dump} (engine/src/java/bytecode/dump). Same arguments as that command.
 *
 * <p>The engine does not analyse methods with jsr or ret; this program prints {@code unanalyzable} for them too and
 * lists them on stderr, so that the two outputs are equal and the refused methods are known.
 */
public final class Dump {
  private final String interpreter;
  private final int flags;
  private final List<String> refused = new ArrayList<>();

  private Dump(String interpreter, int flags) {
    this.interpreter = interpreter;
    this.flags = flags;
  }

  public static void main(String[] args) throws Exception {
    boolean digest = false;
    String interpreter = "source";
    String only = null;
    int flags = 0;
    List<Map.Entry<String, byte[]>> classes = new ArrayList<>();
    for (int index = 0; index < args.length; index++) {
      switch (args[index]) {
        case "--digest" -> digest = true;
        case "--skip-frames" -> flags |= ClassReader.SKIP_FRAMES;
        case "--interpreter" -> interpreter = args[++index];
        case "--only" -> only = args[++index];
        default -> read(Paths.get(args[index]), classes);
      }
    }
    classes.sort(Map.Entry.comparingByKey());
    PrintStream out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
    for (Map.Entry<String, byte[]> entry : classes) {
      if (only != null && !entry.getKey().contains(only)) {
        continue;
      }
      Dump dump = new Dump(interpreter, flags);
      String text = dump.text(entry.getValue());
      String name = escaped(entry.getKey());
      for (String method : dump.refused) {
        System.err.println(name + " refused " + escaped(method));
      }
      if (digest) {
        byte[] hash = MessageDigest.getInstance("SHA-256").digest(text.getBytes(StandardCharsets.UTF_8));
        StringBuilder hex = new StringBuilder();
        for (byte part : hash) {
          hex.append(String.format("%02x", part));
        }
        out.println("digest " + name + " " + hex);
      } else {
        out.println("entry " + name);
        out.println(text);
      }
    }
    out.flush();
  }

  private static void read(Path input, List<Map.Entry<String, byte[]>> classes) throws IOException {
    if (Files.isDirectory(input)) {
      try (Stream<Path> files = Files.walk(input)) {
        for (Path file : files.filter(Files::isRegularFile).filter(file -> file.toString().endsWith(".class")).toList()) {
          classes.add(Map.entry(input.relativize(file).toString().replace('\\', '/'), Files.readAllBytes(file)));
        }
      }
    } else if (input.toString().endsWith(".class")) {
      classes.add(Map.entry(input.getFileName().toString(), Files.readAllBytes(input)));
    } else {
      try (ZipFile jar = new ZipFile(input.toFile())) {
        for (Enumeration<? extends ZipEntry> entries = jar.entries(); entries.hasMoreElements(); ) {
          ZipEntry entry = entries.nextElement();
          if (entry.getName().endsWith(".class")) {
            try (InputStream stream = jar.getInputStream(entry)) {
              ByteArrayOutputStream bytes = new ByteArrayOutputStream();
              stream.transferTo(bytes);
              classes.add(Map.entry(entry.getName(), bytes.toByteArray()));
            }
          }
        }
      }
    }
  }

  /** Everything but printable ASCII is escaped by UTF-16 unit; an unpaired surrogate is printed as U+FFFD. */
  static String escaped(String text) {
    if (text == null) {
      return "<null>";
    }
    StringBuilder out = new StringBuilder();
    for (int index = 0; index < text.length(); index++) {
      char unit = text.charAt(index);
      boolean paired = Character.isHighSurrogate(unit) && index + 1 < text.length()
          && Character.isLowSurrogate(text.charAt(index + 1));
      if (paired) {
        out.append(String.format("\\u%04x\\u%04x", (int) unit, (int) text.charAt(++index)));
      } else if (Character.isSurrogate(unit)) {
        out.append("\\ufffd");
      } else if (unit >= 0x21 && unit <= 0x7e && unit != '\\') {
        out.append(unit);
      } else {
        out.append(String.format("\\u%04x", (int) unit));
      }
    }
    return out.toString();
  }

  private static String optional(String text) {
    return text == null ? "-" : "=" + escaped(text);
  }

  private static <T> String list(List<T> items, Function<T, String> show) {
    return items == null ? "[]" : items.stream().map(show).collect(Collectors.joining(",", "[", "]"));
  }

  private static String element(Object value) {
    if (value instanceof Byte number) {
      return "B" + number;
    } else if (value instanceof Boolean flag) {
      return "Z" + (flag ? 1 : 0);
    } else if (value instanceof Character unit) {
      return "C" + (int) unit.charValue();
    } else if (value instanceof Short number) {
      return "S" + number;
    } else if (value instanceof Integer number) {
      return "I" + number;
    } else if (value instanceof Long number) {
      return "J" + number;
    } else if (value instanceof Float number) {
      return String.format("F%08x", Float.floatToRawIntBits(number));
    } else if (value instanceof Double number) {
      return String.format("D%016x", Double.doubleToRawLongBits(number));
    } else if (value instanceof String text) {
      return "s" + escaped(text);
    } else if (value instanceof Type type) {
      return "c" + escaped(type.getDescriptor());
    } else if (value instanceof String[] constant) {
      return "e" + escaped(constant[0]) + "." + escaped(constant[1]);
    } else if (value instanceof AnnotationNode nested) {
      return "@" + annotation(nested);
    } else if (value instanceof List<?> values) {
      return list(new ArrayList<Object>(values), Dump::element);
    }
    throw new IllegalStateException("element " + value);
  }

  private static String annotation(AnnotationNode found) {
    List<String> values = new ArrayList<>();
    for (int index = 0; found.values != null && index + 1 < found.values.size(); index += 2) {
      values.add(escaped((String) found.values.get(index)) + "=" + element(found.values.get(index + 1)));
    }
    return escaped(found.desc) + "(" + String.join(",", values) + ")";
  }

  private static String handle(Handle handle) {
    return "h" + handle.getTag() + ":" + escaped(handle.getOwner()) + "." + escaped(handle.getName())
        + escaped(handle.getDesc()) + ":" + (handle.isInterface() ? 1 : 0);
  }

  private static String constant(Object value) {
    if (value instanceof Integer number) {
      return "I" + number;
    } else if (value instanceof Float number) {
      return String.format("F%08x", Float.floatToRawIntBits(number));
    } else if (value instanceof Long number) {
      return "J" + number;
    } else if (value instanceof Double number) {
      return String.format("D%016x", Double.doubleToRawLongBits(number));
    } else if (value instanceof String text) {
      return "s" + escaped(text);
    } else if (value instanceof Type type) {
      return type.getSort() == Type.METHOD ? "m" + escaped(type.getDescriptor()) : "t" + escaped(type.getInternalName());
    } else if (value instanceof Handle found) {
      return handle(found);
    } else if (value instanceof ConstantDynamic dynamic) {
      List<Object> arguments = new ArrayList<>();
      for (int index = 0; index < dynamic.getBootstrapMethodArgumentCount(); index++) {
        arguments.add(dynamic.getBootstrapMethodArgument(index));
      }
      return "d" + escaped(dynamic.getName()) + ":" + escaped(dynamic.getDescriptor()) + ":"
          + handle(dynamic.getBootstrapMethod()) + ":" + list(arguments, Dump::constant);
    }
    throw new IllegalStateException("constant " + value);
  }

  private static void annotations(StringBuilder out, String indent, List<AnnotationNode> visible,
      List<AnnotationNode> invisible) {
    for (AnnotationNode found : visible == null ? List.<AnnotationNode>of() : visible) {
      out.append(indent).append("annotation visible ").append(annotation(found)).append('\n');
    }
    for (AnnotationNode found : invisible == null ? List.<AnnotationNode>of() : invisible) {
      out.append(indent).append("annotation invisible ").append(annotation(found)).append('\n');
    }
  }

  private static String operand(AbstractInsnNode insn, InsnList list) {
    if (insn instanceof IntInsnNode node) {
      return " " + node.operand;
    } else if (insn instanceof VarInsnNode node) {
      return " " + node.var;
    } else if (insn instanceof TypeInsnNode node) {
      return " " + escaped(node.desc);
    } else if (insn instanceof FieldInsnNode node) {
      return " " + escaped(node.owner) + " " + escaped(node.name) + " " + escaped(node.desc);
    } else if (insn instanceof MethodInsnNode node) {
      return " " + escaped(node.owner) + " " + escaped(node.name) + " " + escaped(node.desc) + " " + (node.itf ? 1 : 0);
    } else if (insn instanceof InvokeDynamicInsnNode node) {
      return " " + escaped(node.name) + " " + escaped(node.desc) + " " + handle(node.bsm) + " "
          + list(List.of(node.bsmArgs), Dump::constant);
    } else if (insn instanceof JumpInsnNode node) {
      return " " + list.indexOf(node.label);
    } else if (insn instanceof LdcInsnNode node) {
      return " " + constant(node.cst);
    } else if (insn instanceof IincInsnNode node) {
      return " " + node.var + " " + node.incr;
    } else if (insn instanceof TableSwitchInsnNode node) {
      return " " + node.min + " " + node.max + " " + list.indexOf(node.dflt) + " "
          + list(node.labels, label -> String.valueOf(list.indexOf(label)));
    } else if (insn instanceof LookupSwitchInsnNode node) {
      List<String> cases = new ArrayList<>();
      for (int index = 0; index < node.keys.size(); index++) {
        cases.add(node.keys.get(index) + ":" + list.indexOf(node.labels.get(index)));
      }
      return " " + list.indexOf(node.dflt) + " [" + String.join(",", cases) + "]";
    } else if (insn instanceof MultiANewArrayInsnNode node) {
      return " " + escaped(node.desc) + " " + node.dims;
    }
    return "";
  }

  private static void code(StringBuilder out, MethodNode method) {
    InsnList list = method.instructions;
    out.append(" code ").append(method.maxStack).append(' ').append(method.maxLocals).append('\n');
    for (TryCatchBlockNode block : method.tryCatchBlocks) {
      out.append(" try ").append(list.indexOf(block.start)).append(' ').append(list.indexOf(block.end)).append(' ')
          .append(list.indexOf(block.handler)).append(' ').append(optional(block.type)).append('\n');
    }
    for (LocalVariableNode local : method.localVariables == null ? List.<LocalVariableNode>of() : method.localVariables) {
      out.append(" local ").append(escaped(local.name)).append(' ').append(escaped(local.desc)).append(' ')
          .append(optional(local.signature)).append(' ').append(list.indexOf(local.start)).append(' ')
          .append(list.indexOf(local.end)).append(' ').append(local.index).append('\n');
    }
    int line = 0;
    for (int index = 0; index < list.size(); index++) {
      AbstractInsnNode insn = list.get(index);
      String shown;
      if (insn instanceof LabelNode) {
        shown = "L";
      } else if (insn instanceof LineNumberNode node) {
        line = node.line;
        shown = "LINE " + node.line + " " + list.indexOf(node.start);
      } else if (insn instanceof FrameNode node) {
        shown = "FRAME " + node.type;
      } else {
        shown = insn.getOpcode() + operand(insn, list);
      }
      out.append(' ').append(index).append(' ').append(line).append(' ').append(shown).append('\n');
    }
  }

  private static String source(SourceValue value, InsnList list) {
    return value.size + value.insns.stream().map(list::indexOf).sorted().map(String::valueOf)
        .collect(Collectors.joining(",", "{", "}"));
  }

  private static String basic(BasicValue value) {
    if (value == BasicValue.UNINITIALIZED_VALUE) {
      return ".";
    } else if (value == BasicValue.REFERENCE_VALUE) {
      return "R";
    }
    return value.getType().getDescriptor();
  }

  private <V extends Value> void frames(StringBuilder out, ClassNode owner, MethodNode method, Interpreter<V> values,
      Function<V, String> show) {
    for (AbstractInsnNode insn : method.instructions) {
      if (insn.getOpcode() == Opcodes.JSR || insn.getOpcode() == Opcodes.RET) {
        refused.add(method.name + method.desc);
        out.append(" unanalyzable\n");
        return;
      }
    }
    Frame<V>[] frames;
    try {
      frames = new Analyzer<>(values).analyze(owner.name, method);
    } catch (AnalyzerException | RuntimeException | AssertionError unanalyzable) {
      out.append(" unanalyzable\n");
      return;
    }
    for (int index = 0; index < frames.length; index++) {
      Frame<V> frame = frames[index];
      if (frame == null) {
        out.append(" @").append(index).append(" -\n");
        continue;
      }
      List<String> locals = new ArrayList<>();
      List<String> stack = new ArrayList<>();
      for (int local = 0; local < frame.getLocals(); local++) {
        locals.add(show.apply(frame.getLocal(local)));
      }
      for (int position = 0; position < frame.getStackSize(); position++) {
        stack.add(show.apply(frame.getStack(position)));
      }
      out.append(" @").append(index).append(' ').append(String.join(" ", locals)).append('|')
          .append(String.join(" ", stack)).append('\n');
    }
  }

  private static void parameterAnnotations(StringBuilder out, String kind, List<AnnotationNode>[] lists) {
    for (int parameter = 0; lists != null && parameter < lists.length; parameter++) {
      for (AnnotationNode found : lists[parameter] == null ? List.<AnnotationNode>of() : lists[parameter]) {
        out.append(" parameter-annotation ").append(kind).append(' ').append(parameter).append(' ')
            .append(annotation(found)).append('\n');
      }
    }
  }

  private void method(StringBuilder out, ClassNode owner, MethodNode method) {
    out.append("method ").append(method.access).append(' ').append(escaped(method.name)).append(' ')
        .append(escaped(method.desc)).append(' ').append(optional(method.signature)).append(' ')
        .append(list(method.exceptions, Dump::escaped)).append('\n');
    for (ParameterNode parameter : method.parameters == null ? List.<ParameterNode>of() : method.parameters) {
      out.append(" parameter ").append(optional(parameter.name)).append(' ').append(parameter.access).append('\n');
    }
    if (method.annotationDefault != null) {
      out.append(" default ").append(element(method.annotationDefault)).append('\n');
    }
    annotations(out, " ", method.visibleAnnotations, method.invisibleAnnotations);
    parameterAnnotations(out, "visible", method.visibleParameterAnnotations);
    parameterAnnotations(out, "invisible", method.invisibleParameterAnnotations);
    if (method.instructions.size() > 0 || method.maxStack > 0 || method.maxLocals > 0) {
      code(out, method);
    }
    if (interpreter.equals("source")) {
      frames(out, owner, method, new SourceInterpreter(), value -> source(value, method.instructions));
    } else if (interpreter.equals("basic")) {
      frames(out, owner, method, new BasicInterpreter(), Dump::basic);
    }
  }

  private String text(byte[] bytes) {
    ClassNode node = new ClassNode();
    try {
      new ClassReader(bytes).accept(node, flags);
    } catch (RuntimeException unreadable) {
      return "unreadable\n";
    }
    StringBuilder out = new StringBuilder();
    out.append("class ").append(escaped(node.name)).append(' ').append(node.version).append(' ').append(node.access)
        .append(' ').append(optional(node.signature)).append(' ').append(optional(node.superName)).append(' ')
        .append(list(node.interfaces, Dump::escaped)).append('\n');
    out.append("source ").append(optional(node.sourceFile)).append(' ').append(optional(node.sourceDebug)).append('\n');
    out.append("outer ").append(optional(node.outerClass)).append(' ').append(optional(node.outerMethod)).append(' ')
        .append(optional(node.outerMethodDesc)).append('\n');
    for (InnerClassNode inner : node.innerClasses) {
      out.append("inner ").append(escaped(inner.name)).append(' ').append(optional(inner.outerName)).append(' ')
          .append(optional(inner.innerName)).append(' ').append(inner.access).append('\n');
    }
    annotations(out, "", node.visibleAnnotations, node.invisibleAnnotations);
    for (FieldNode field : node.fields) {
      out.append("field ").append(field.access).append(' ').append(escaped(field.name)).append(' ')
          .append(escaped(field.desc)).append(' ').append(optional(field.signature)).append(' ')
          .append(field.value == null ? "-" : constant(field.value)).append('\n');
      annotations(out, " ", field.visibleAnnotations, field.invisibleAnnotations);
    }
    for (MethodNode method : node.methods) {
      method(out, node, method);
    }
    return out.toString();
  }
}
