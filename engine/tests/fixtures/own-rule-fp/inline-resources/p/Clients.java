package p;

import java.io.ByteArrayInputStream;
import java.io.Closeable;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.ObjectInputStream;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.ServerSocket;
import java.sql.PreparedStatement;
import java.util.jar.Manifest;
import java.sql.SQLException;
import play.db.DB;
import play.mvc.Controller;

class Clients extends Controller {
  static class Remote implements software.amazon.awssdk.utils.SdkAutoCloseable {
    @Override public void close() {}
    int call() { return 1; }
  }

  static class Queue {
    Queue(Remote first, Remote second) {}
    int size() { return 0; }
  }

  static class Provider {
    Queue create(Remote remote) { return new Queue(remote, remote); }
    Queue wrap(Remote remote) { return new Queue(remote, remote); }
  }

  static class Frame implements Closeable {
    Frame(byte[] bytes) {}
    Frame(File file) {}
    Frame(byte[] bytes, File file) {}
    Frame(byte[] bytes, int offset, int length) {}
    Object read() { return null; }
    @Override public void close() {}
  }

  static Queue held = new Queue(openRemote(), openRemote());
  Queue current;
  Queue local;

  static class Page extends Controller {
    static void renderBinary(Object body) {}
    static void send(File file) throws IOException { renderBinary(new FileInputStream(file)); }
  }

  static Remote openRemote() { return new Remote(); }
  static Object load(InputStream in) { return in; }

  Queue handedOff() {
    current = new Queue(openRemote(), openRemote());
    this.local = new Provider().create(openRemote());
    return new Queue(openRemote(), openRemote());
  }

  int notHandedOff() {
    Queue kept = new Queue(openRemote(), openRemote());
    current = new Provider().wrap(openRemote());
    return kept.size() + new Queue(openRemote(), openRemote()).size();
  }

  Manifest consumed(File file) throws IOException {
    Queue local;
    local = new Queue(openRemote(), openRemote());
    current = local;
    return new Manifest(new FileInputStream(file));
  }

  void bound(String sql) throws SQLException {
    try (PreparedStatement statement = DB.getConnection().prepareStatement(sql)) {
      statement.execute();
    }
  }

  static void sinks(File file) throws IOException {
    renderBinary(new FileInputStream(file), "a");
    load(new FileInputStream(file));
  }

  Object memory(byte[] bytes, File file) throws IOException, ClassNotFoundException {
    Object first = new Frame(bytes).read();
    Object slice = new Frame(bytes, 0, bytes.length).read();
    Object second = new ObjectInputStream(new ByteArrayInputStream(bytes)).readObject();
    return first.toString() + slice + second + new Frame(file).read() + new Frame(bytes, file).read();
  }

  int freePort() throws IOException {
    return new ServerSocket(0).getLocalPort();
  }

  void sendOnce(DatagramPacket packet, int port) throws IOException {
    new DatagramSocket(port).send(packet);
  }

  static class Holder {
    Holder(Object kept) {}
  }

  Holder sdkOnly(File file) throws IOException, SQLException {
    this.held2 = new Holder(openRemote());
    held2 = new Holder(java.sql.DriverManager.getConnection("jdbc:x"));
    held2 = new Holder(new FileInputStream(file));
    return new Holder(new java.net.URLClassLoader(new java.net.URL[0]));
  }

  Holder held2;
}
