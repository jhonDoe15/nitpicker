package nitpicker.host.load;

import java.nio.charset.StandardCharsets;
import java.util.Map;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ClassVisitor;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.MethodVisitor;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.Type;

final class ExitRewriter {
  private static final String EXIT = Type.getInternalName(Exit.class);
  private static final String SYSTEM = "java/lang/System";
  private static final String SYSTEM_EXIT = "exit(I)V";
  private static final String RUNTIME = "java/lang/Runtime";
  private static final Map<String, String> RUNTIME_CALLS =
      Map.of(
          SYSTEM_EXIT,
          "exit",
          "halt(I)V",
          "halt",
          "addShutdownHook(Ljava/lang/Thread;)V",
          "addHook",
          "removeShutdownHook(Ljava/lang/Thread;)Z",
          "removeHook");
  private static final byte[][] MARKERS = {
    "exit".getBytes(StandardCharsets.US_ASCII),
    "halt".getBytes(StandardCharsets.US_ASCII),
    "ShutdownHook".getBytes(StandardCharsets.US_ASCII),
  };

  private ExitRewriter() {}

  static byte[] rewrite(byte[] bytes) {
    if (!mentionsExit(bytes)) {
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

  private static boolean mentionsExit(byte[] bytes) {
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

  private static final class Classes extends ClassVisitor {
    Classes(ClassWriter writer) {
      super(Opcodes.ASM9, writer);
    }

    @Override
    public MethodVisitor visitMethod(
        int access, String name, String descriptor, String signature, String[] exceptions) {
      return new Calls(super.visitMethod(access, name, descriptor, signature, exceptions));
    }
  }

  private static final class Calls extends MethodVisitor {
    Calls(MethodVisitor next) {
      super(Opcodes.ASM9, next);
    }

    @Override
    public void visitMethodInsn(
        int opcode, String owner, String name, String descriptor, boolean isInterface) {
      if (SYSTEM.equals(owner) && SYSTEM_EXIT.equals(name + descriptor)) {
        super.visitMethodInsn(Opcodes.INVOKESTATIC, EXIT, name, descriptor, false);
      } else if (RUNTIME.equals(owner) && RUNTIME_CALLS.containsKey(name + descriptor)) {
        super.visitInsn(Opcodes.SWAP);
        super.visitInsn(Opcodes.POP);
        super.visitMethodInsn(
            Opcodes.INVOKESTATIC, EXIT, RUNTIME_CALLS.get(name + descriptor), descriptor, false);
      } else {
        super.visitMethodInsn(opcode, owner, name, descriptor, isInterface);
      }
    }
  }
}
