package p;
import java.util.*;
public class N {
	private final Map<Byte, String> bm = new HashMap<>();
	private final Map<Boolean, String> zm = new HashMap<>();
	private final Map<Integer, String> im = new HashMap<>();
	private final Map<Long, String> lm = new HashMap<>();
	private final Map<String, Map<String, String>> nested = new HashMap<>();
	int b(byte k) { if (bm.containsKey(k)) { return bm.get(k).length(); } return 0; }
	String z(boolean k) { if (zm.containsKey(k)) { return zm.get(k); } return ""; }
	int i(int k) { if (im.containsKey(k)) { return im.get(k).length(); } return 0; }
	int l(long k) { if (lm.containsKey(k)) { return lm.get(k).length(); } return 0; }
	int ib(Integer k) { if (im.containsKey(k)) { return im.get(k).length(); } return 0; }
	int c() { if (im.containsKey(3)) { return im.get(3).length(); } return 0; }
	String n(String a, String v) {
		if (nested.containsKey(a) && nested.get(a).containsKey(v)) {
			return nested.get(a).get(v);
		}
		return "";
	}
}
