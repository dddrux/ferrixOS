package java.util;
public class Timer implements Runnable {
    private Vector tasks = new Vector();
    private boolean cancelled;
    private Thread thread;
    public Timer() { thread = new Thread(this); thread.start(); }
    private void add(TimerTask t, long delay, long period, boolean fixed) {
        if (cancelled) throw new IllegalStateException();
        if (delay < 0 || t.scheduled) throw new IllegalArgumentException();
        t.next = System.currentTimeMillis() + delay; t.period = period; t.fixed = fixed; t.scheduled = true;
        tasks.addElement(t);
    }
    public void schedule(TimerTask t, long delay) { add(t, delay, 0, false); }
    public void schedule(TimerTask t, long delay, long period) { if (period <= 0) throw new IllegalArgumentException(); add(t, delay, period, false); }
    public void scheduleAtFixedRate(TimerTask t, long delay, long period) { if (period <= 0) throw new IllegalArgumentException(); add(t, delay, period, true); }
    public void schedule(TimerTask t, Date when) { add(t, Math.max(0L, when.getTime() - System.currentTimeMillis()), 0, false); }
    public void cancel() { cancelled = true; tasks.removeAllElements(); }
    public void run() {
        while (!cancelled) {
            long now = System.currentTimeMillis();
            TimerTask due = null;
            for (int i = 0; i < tasks.size(); i++) {
                TimerTask t = (TimerTask) tasks.elementAt(i);
                if (t.cancelled) { tasks.removeElementAt(i); i--; continue; }
                if (t.next <= now && (due == null || t.next < due.next)) due = t;
            }
            if (due != null) {
                if (due.period > 0) due.next = due.fixed ? due.next + due.period : now + due.period;
                else tasks.removeElement(due);
                try { due.run(); } catch (Throwable e) { }
            } else {
                try { Thread.sleep(5); } catch (InterruptedException e) { }
            }
        }
    }
}
