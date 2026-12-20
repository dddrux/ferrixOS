package javax.microedition.lcdui;
public class StringItem extends Item {
    private String text; private int app;
    public StringItem(String label, String text) { this.label = label; this.text = text; }
    public StringItem(String label, String text, int appearance) { this(label, text); app = appearance; }
    public String getText() { return text; } public void setText(String t) { text = t; }
    public int getAppearanceMode() { return app; } public void setFont(Font f) {} public Font getFont() { return null; }
    boolean foco() { return def != null || app != PLAIN; }
    void desenhar(Graphics g, Font f, int y, int w, boolean fc) {
        g.setColor(app == HYPERLINK ? 0x0000C0 : 0); String s = label != null && label.length() > 0 ? (text != null ? new StringBuffer(label).append(" ").append(text).toString() : label) : text;
        if (s != null) g.drawString(s, 4, y + 2, Graphics.TOP | Graphics.LEFT);
    }
}
