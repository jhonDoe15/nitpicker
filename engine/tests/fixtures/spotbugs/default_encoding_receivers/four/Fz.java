package four; import java.io.*;
class Fz extends FileWriter { Fz(String a) throws IOException { super(a, java.nio.charset.StandardCharsets.UTF_8); } }
class Bz extends ByteArrayOutputStream { }
