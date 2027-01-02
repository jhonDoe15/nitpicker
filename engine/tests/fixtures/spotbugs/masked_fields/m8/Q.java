package m8;
import java.util.*;
class Q { protected List<String> items; 
  static class In extends Q { protected List<String> items = new ArrayList<>(); int n(){ return items.size(); } }
  void f(){ new Q(){ protected List<String> items = new ArrayList<>(); int n(){ return items.size(); } }.n(); } int z(){ return items.size(); } }
class Q2 extends Q { protected List<String> items = new ArrayList<>(); int n(){ return items.size(); } }
class Q3 { protected List<String> its; int z(){ return its.size(); } }
class Q4 extends Q3 { protected List<String> its = new ArrayList<>(); int n(){ return its.size(); } }
class Q5 { protected List<String> itx = new ArrayList<>(); }
class Q6 extends Q5 { protected List<String> itx = new ArrayList<>(); int n(){ return itx.size(); } }
