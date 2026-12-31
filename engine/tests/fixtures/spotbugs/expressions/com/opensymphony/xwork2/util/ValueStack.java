package com.opensymphony.xwork2.util;
public interface ValueStack {
  Object findValue(String a);
  String findString(String a);
  void setValue(String a, Object b);
}
