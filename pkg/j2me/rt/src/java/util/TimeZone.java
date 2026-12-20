package java.util;
public class TimeZone {
    private String id; private int offset;
    private static TimeZone def = new TimeZone("GMT", 0);
    private TimeZone(String id, int off) { this.id = id; this.offset = off; }
    public static TimeZone getDefault() { return def; }
    public static TimeZone getTimeZone(String id) { return new TimeZone(id, 0); }
    public static String[] getAvailableIDs() { return new String[] { "GMT" }; }
    public String getID() { return id; }
    public int getRawOffset() { return offset; }
    public int getOffset(int era, int year, int month, int day, int dow, int millis) { return offset; }
    public boolean useDaylightTime() { return false; }
}
