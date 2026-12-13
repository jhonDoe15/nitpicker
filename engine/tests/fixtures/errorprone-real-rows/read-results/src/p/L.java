package p;
import java.util.*;
import java.util.concurrent.CountDownLatch;
public class L {
	void m(int n) {
		List<CountDownLatch> latches = new ArrayList<>();
		latches.add(new CountDownLatch(1));
		latches.remove(n).countDown();
	}
	void k(int n) {
		List<CountDownLatch> latches = new ArrayList<>();
		latches.add(new CountDownLatch(1));
		latches.remove(n);
	}
	void j(int n) {
		List<CountDownLatch> latches = new ArrayList<>();
		latches.add(new CountDownLatch(1));
		CountDownLatch c = latches.remove(n);
		System.out.println(c);
	}
}
