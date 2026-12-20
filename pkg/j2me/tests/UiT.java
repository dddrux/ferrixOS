import javax.microedition.lcdui.*;
public class U {
  public static int run() {
    int ok = 0;
    List l = new List("Menu", Choice.IMPLICIT); l.append("A", null); l.append("B", null);
    if (l.size() == 2 && l.getString(1).equals("B") && l.getSelectedIndex() == 0) ok |= 1;
    Form f = new Form("F"); f.append("hello"); f.append(new TextField("n", "x", 5, 0)); f.append(new Gauge("g", true, 10, 3));
    if (f.size() == 3) ok |= 2;
    Alert a = new Alert("t", "texto", null, AlertType.INFO); if (a.getString().equals("texto")) ok |= 4;
    Display d = Display.getDisplay(null); d.setCurrent(a, l); d.setCurrent(f);
    ok |= 8;
    return ok;
  }
}
