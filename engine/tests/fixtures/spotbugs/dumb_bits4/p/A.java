package p;

public class A {
    int n1(byte b) { return (byte) (b | 0x200); }
    int n2(byte b) { return (byte) ((b | 0x200)); }
    int n3(byte b) { return b | 0x200; }
}
