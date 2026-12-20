package javax.microedition.lcdui;
public class ImageItem extends Item {
    public static final int LAYOUT_NEWLINE_BEFORE = 0x100, LAYOUT_NEWLINE_AFTER = 0x200;
    private Image img; private String alt;
    public ImageItem(String label, Image i, int layout, String alt) { this.label = label; img = i; this.alt = alt; }
    public Image getImage() { return img; } public void setImage(Image i) { img = i; } public String getAltText() { return alt; } public void setAltText(String a) { alt = a; }
    boolean foco() { return false; }
    int altura(Font f, int w) { return img != null ? img.getHeight() + 4 : f.getHeight() + 4; }
    void desenhar(Graphics g, Font f, int y, int w, boolean fc) { if (img != null) g.drawImage(img, 4, y + 2, Graphics.TOP | Graphics.LEFT); else if (alt != null) { g.setColor(0); g.drawString(alt, 4, y + 2, Graphics.TOP | Graphics.LEFT); } }
}
