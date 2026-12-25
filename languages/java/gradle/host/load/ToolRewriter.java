package nitpicker.host.load;

import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.Optional;
import java.util.Set;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ClassVisitor;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.Handle;
import org.objectweb.asm.MethodVisitor;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.Type;

final class ToolRewriter {
  private static final String EXIT = Type.getInternalName(Exit.class);
  private static final String SYSTEM = "java/lang/System";
  private static final String SYSTEM_EXIT = "exit(I)V";
  private static final String RUNTIME = "java/lang/Runtime";
  private static final Set<String> RUNTIME_METHODS =
      Set.of(
          SYSTEM_EXIT,
          "halt(I)V",
          "addShutdownHook(Ljava/lang/Thread;)V",
          "removeShutdownHook(Ljava/lang/Thread;)Z");
  private static final String URL_LOADER = "java/net/URLClassLoader";
  private static final String URLS_ONLY = "([Ljava/net/URL;)V";
  private static final String URLS_AND_PARENT = "([Ljava/net/URL;Ljava/lang/ClassLoader;)V";
  private static final byte[][] MARKERS = {
    "exit".getBytes(StandardCharsets.US_ASCII),
    "halt".getBytes(StandardCharsets.US_ASCII),
    "ShutdownHook".getBytes(StandardCharsets.US_ASCII),
    URL_LOADER.getBytes(StandardCharsets.US_ASCII),
  };

  private ToolRewriter() {}

  static byte[] rewrite(byte[] bytes) {
    if (!mentionsAny(bytes)) {
      return bytes;
    }
    try {
      ClassReader reader = new ClassReader(bytes);
      ClassWriter writer = new ClassWriter(reader, 0);
      reader.accept(new Classes(writer), 0);
      return writer.toByteArray();
    } catch (RuntimeException unreadable) {
      return bytes;
    }
  }

  private static boolean mentionsAny(byte[] bytes) {
    for (byte[] marker : MARKERS) {
      if (indexOf(bytes, marker) >= 0) {
        return true;
      }
    }
    return false;
  }

  private static int indexOf(byte[] bytes, byte[] marker) {
    int last = bytes.length - marker.length;
    for (int start = 0; start <= last; start++) {
      int offset = 0;
      while (offset < marker.length && bytes[start + offset] == marker[offset]) {
        offset++;
      }
      if (offset == marker.length) {
        return start;
      }
    }
    return -1;
  }

  private static Optional<Handle> replacement(String owner, String name, String descriptor) {
    if (SYSTEM.equals(owner) && SYSTEM_EXIT.equals(name + descriptor)) {
      return Optional.of(ofExit(name, descriptor));
    }
    if (RUNTIME.equals(owner) && RUNTIME_METHODS.contains(name + descriptor)) {
      return Optional.of(ofExit(name, "(L" + RUNTIME + ";" + descriptor.substring(1)));
    }
    return Optional.empty();
  }

  private static Object hosted(Object argument) {
    return argument instanceof Handle method
        ? replacement(method.getOwner(), method.getName(), method.getDesc()).orElse(method)
        : argument;
  }

  private static Handle ofExit(String name, String descriptor) {
    return new Handle(Opcodes.H_INVOKESTATIC, EXIT, name, descriptor, false);
  }

  private static final class Classes extends ClassVisitor {
    private Optional<Type> literal = Optional.empty();

    Classes(ClassWriter writer) {
      super(Opcodes.ASM9, writer);
    }

    @Override
    public void visit(
        int version,
        int access,
        String name,
        String signature,
        String superName,
        String[] interfaces) {
      if ((version & 0xFFFF) >= Opcodes.V1_5) {
        literal = Optional.of(Type.getObjectType(name));
      }
      super.visit(version, access, name, signature, superName, interfaces);
    }

    @Override
    public MethodVisitor visitMethod(
        int access, String name, String descriptor, String signature, String[] exceptions) {
      return new Calls(
          super.visitMethod(access, name, descriptor, signature, exceptions), literal);
    }
  }

  private static final class Calls extends MethodVisitor {
    private final Optional<Type> caller;

    Calls(MethodVisitor next, Optional<Type> caller) {
      super(Opcodes.ASM9, next);
      this.caller = caller;
    }

    @Override
    public void visitMethodInsn(
        int opcode, String owner, String name, String descriptor, boolean isInterface) {
      Optional<Handle> hosted = replacement(owner, name, descriptor);
      if (hosted.isPresent()) {
        super.visitMethodInsn(Opcodes.INVOKESTATIC, EXIT, name, hosted.get().getDesc(), false);
      } else if (caller.isPresent() && opensOnSystemLoader(owner, name, descriptor)) {
        super.visitLdcInsn(caller.get());
        super.visitMethodInsn(
            Opcodes.INVOKEVIRTUAL,
            "java/lang/Class",
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            false);
        super.visitMethodInsn(opcode, owner, name, URLS_AND_PARENT, isInterface);
      } else {
        super.visitMethodInsn(opcode, owner, name, descriptor, isInterface);
      }
    }

    @Override
    public void visitMaxs(int maxStack, int maxLocals) {
      super.visitMaxs(maxStack + 1, maxLocals);
    }

    @Override
    public void visitInvokeDynamicInsn(
        String name, String descriptor, Handle bootstrap, Object... arguments) {
      Object[] hosted = Arrays.stream(arguments).map(ToolRewriter::hosted).toArray();
      super.visitInvokeDynamicInsn(name, descriptor, bootstrap, hosted);
    }

    private static boolean opensOnSystemLoader(String owner, String name, String descriptor) {
      return URL_LOADER.equals(owner) && "<init>".equals(name) && URLS_ONLY.equals(descriptor);
    }
  }
}
