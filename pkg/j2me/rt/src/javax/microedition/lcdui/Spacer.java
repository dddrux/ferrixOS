package javax.microedition.lcdui;
public class Spacer extends Item { int h; public Spacer(int w, int h) { this.h = h; } public void setMinimumSize(int w, int h) { this.h = h; }
    int altura(Font f, int w) { return h; } boolean foco() { return false; } void desenhar(Graphics g, Font f, int y, int w, boolean fc) {} }
