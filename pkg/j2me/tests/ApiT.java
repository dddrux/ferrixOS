public class T {
  public static int run() {
    int ok = 0;
    if (Math.floor(-1.5) == -2.0) ok |= 1;
    if (Math.ceil(1.2) == 2.0) ok |= 2;
    if (Math.abs(Math.pow(2, 10) - 1024) < 1e-9 && Math.abs(Math.pow(2, 0.5) - 1.4142135) < 1e-6) ok |= 4;
    if (Math.abs(Math.atan2(1, 1) - 0.7853981) < 1e-6 && Math.abs(Math.exp(1) - 2.718281828) < 1e-6 && Math.abs(Math.log(10) - 2.302585) < 1e-6) ok |= 8;
    StringBuffer sb = new StringBuffer("abc"); sb.insert(1, "X").reverse();
    if (sb.toString().equals("cbXa") && "Hello".toUpperCase().equals("HELLO") && "a-b".replace('-', '+').equals("a+b")) ok |= 16;
    if (Long.parseLong("-1234567890123") == -1234567890123L && Long.toString(255L, 16).equals("ff") && Character.isDigit('7') && Boolean.TRUE.booleanValue()) ok |= 32;
    int[] a = {1, 2, 3}; int[] b = (int[]) a.clone(); b[0] = 9;
    if (a[0] == 1 && b[0] == 9 && Integer.toHexString(255).equals("ff")) ok |= 64;
    java.util.Calendar c = java.util.Calendar.getInstance(); c.setTime(new java.util.Date(86400000L * 365));
    if (c.get(java.util.Calendar.YEAR) == 1971 && c.get(java.util.Calendar.MONTH) == 0) ok |= 128;
    try { javax.microedition.io.Connector.open("http://x"); } catch (java.io.IOException e) { ok |= 256; }
    Object o = new javax.microedition.lcdui.Ticker("x"); ok |= 512;
    return ok;
  }
}
