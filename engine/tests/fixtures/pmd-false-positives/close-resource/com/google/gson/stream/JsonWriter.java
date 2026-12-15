package com.google.gson.stream;

import java.io.Closeable;
import java.io.Writer;

public class JsonWriter implements Closeable {
  public JsonWriter(Writer out) {}
  public JsonWriter beginObject() { return this; }
  public JsonWriter name(String name) { return this; }
  public JsonWriter value(long value) { return this; }
  @Override public void close() {}
}
