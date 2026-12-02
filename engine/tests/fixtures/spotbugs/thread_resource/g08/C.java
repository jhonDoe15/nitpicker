package g08;
import java.io.*;
import java.net.Socket;
import java.security.MessageDigest;
import java.sql.*;
import java.text.SimpleDateFormat;
import java.util.Random;
import java.util.Scanner;
class C {
 Connection connection;
 Statement statement;
 ResultSet results;
 InputStream in;
 OutputStream out;
 Writer writer;
 BufferedReader reader;
 Socket socket;
 Scanner scanner;
 SimpleDateFormat format = new SimpleDateFormat("yyyy");
 Random random;
 MessageDigest digest;
 void start() {
  new Thread(() -> {
   try {
    connection.commit();
    statement.execute("x");
    results.next();
    in.read();
    out.write(1);
    writer.write("x");
    reader.readLine();
    socket.getInputStream();
    scanner.nextLine();
    format.format(new java.util.Date());
    random.nextInt();
    digest.update((byte) 1);
   } catch (Exception e) {
    throw new RuntimeException(e);
   }
  }).start();
 }
 void other() throws Exception {
  connection.commit();
  statement.execute("x");
  results.next();
  in.read();
  out.write(1);
  writer.write("x");
  reader.readLine();
  socket.getInputStream();
  scanner.nextLine();
  format.format(new java.util.Date());
  random.nextInt();
  digest.update((byte) 1);
 }
}
