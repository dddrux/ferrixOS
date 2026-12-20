package javax.microedition.lcdui;
public class Gauge extends Item {
    public static final int INDEFINITE = -1, CONTINUOUS_IDLE = 0, INCREMENTAL_IDLE = 1, CONTINUOUS_RUNNING = 2, INCREMENTAL_UPDATING = 3;
    private int val, max; private boolean inter;
    public Gauge(String label, boolean interactive, int max, int val) { this.label = label; inter = interactive; this.max = max; this.val = val; }
    public int getValue() { return val; } public void setValue(int v) { val = Math.max(0, max > 0 ? Math.min(v, max) : v); }
    public int getMaxValue() { return max; } public void setMaxValue(int m) { max = m; } public boolean isInteractive() { return inter; }
    boolean foco() { return inter; }
    void tecla(int a, int k) { if (a == Canvas.LEFT) setValue(val - 1); else if (a == Canvas.RIGHT) setValue(val + 1); else return; notifyStateChanged(); }
    void desenhar(Graphics g, Font f, int y, int w, boolean fc) {
        g.setColor(0); if (label != null) g.drawString(label, 4, y + 2, Graphics.TOP | Graphics.LEFT);
        int by = y + f.getHeight() + 4, bw = w - 12; g.drawRect(4, by, bw, 8); if (max > 0) g.fillRect(5, by + 1, (bw - 1) * val / max, 7);
    }
    int altura(Font f, int w) { return f.getHeight() + 18; }
}
