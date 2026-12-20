package javax.microedition.lcdui;
public class Alert extends Screen {
    public static final int FOREVER = -2;
    private String text; private Image image; private AlertType type; private int timeout = 3000; private long t0; Displayable next; Gauge indicator;
    public static final Command DISMISS_COMMAND = new Command("OK", Command.OK, 0);
    public Alert(String title) { this.title = title; }
    public Alert(String title, String text, Image img, AlertType t) { this.title = title; this.text = text; image = img; type = t; }
    public String getString() { return text; } public void setString(String s) { text = s; }
    public Image getImage() { return image; } public void setImage(Image i) { image = i; }
    public AlertType getType() { return type; } public void setType(AlertType t) { type = t; }
    public int getTimeout() { return timeout; } public void setTimeout(int t) { timeout = t; }
    public Gauge getIndicator() { return indicator; } public void setIndicator(Gauge g) { indicator = g; }
    void fechar() { Display d = Display.getDisplay(null); if (next != null) d.setCurrent(next); }
    protected void keyPressed(int k) { if (k == -5 || getGameAction(k) == FIRE || k == -6) { fire(DISMISS_COMMAND); fechar(); } }
    protected void paint(Graphics g) {
        fundo(g);
        if (timeout > 0) { long n = System.currentTimeMillis(); if (t0 == 0) t0 = n; if (n - t0 >= timeout) { fechar(); return; } repaint(); }
        int w = getWidth(), y = topo() + 6;
        if (image != null) { g.drawImage(image, w / 2, y, Graphics.HCENTER | Graphics.TOP); y += image.getHeight() + 4; }
        g.setColor(0); String[] l = quebrar(text, w - 8);
        for (int i = 0; i < l.length; i++) { g.drawString(l[i], 4, y, Graphics.TOP | Graphics.LEFT); y += font.getHeight() + 1; }
    }
}
