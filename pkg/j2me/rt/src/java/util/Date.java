package java.util;
public class Date {
    private long time;
    public Date() { time = System.currentTimeMillis(); }
    public Date(long t) { time = t; }
    public long getTime() { return time; }
    public void setTime(long t) { time = t; }
    public boolean equals(Object o) { return (o instanceof Date) && ((Date) o).time == time; }
    public int hashCode() { return (int) (time ^ (time >>> 32)); }
    public boolean before(Date d) { return time < d.time; }
    public boolean after(Date d) { return time > d.time; }
    public String toString() {
        Calendar c = Calendar.getInstance(); c.setTime(this);
        StringBuffer sb = new StringBuffer();
        sb.append(c.get(Calendar.YEAR)).append('-'); p2(sb, c.get(Calendar.MONTH) + 1); sb.append('-'); p2(sb, c.get(Calendar.DAY_OF_MONTH));
        sb.append(' '); p2(sb, c.get(Calendar.HOUR_OF_DAY)); sb.append(':'); p2(sb, c.get(Calendar.MINUTE)); sb.append(':'); p2(sb, c.get(Calendar.SECOND));
        return sb.toString();
    }
    private static void p2(StringBuffer sb, int v) { if (v < 10) sb.append('0'); sb.append(v); }
}
