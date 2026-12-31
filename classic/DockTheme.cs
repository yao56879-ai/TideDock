using System.Drawing;

// Immutable swatches selected by the wallpaper that was actually applied.
sealed class DockTheme {
    public readonly string Phase;
    public readonly Color Surface,Ink,Hint,Accent,Danger,Rule,Hover,Pressed,Mark,DangerHover,Off,Wave;
    public readonly Color GlassTop,GlassBottom,Edge;
    DockTheme(string phase,string surface,string ink,string hint,string accent,string danger,
              string rule,string hover,string pressed,string mark,string dangerHover,string off,string wave,
              string top,string bottom,string edge){
        Phase=phase;
        Surface=Art.C(surface);Ink=Art.C(ink);Hint=Art.C(hint);Accent=Art.C(accent);Danger=Art.C(danger);
        Rule=Art.C(rule);Hover=Art.C(hover);Pressed=Art.C(pressed);Mark=Art.C(mark);
        DangerHover=Art.C(dangerHover);Off=Art.C(off);Wave=Art.C(wave);
        GlassTop=Color.FromArgb(222,Art.C(top));GlassBottom=Color.FromArgb(213,Art.C(bottom));Edge=Art.C(edge);
    }
    public static readonly DockTheme Day=new DockTheme("Day",
        "F3F9FE","16314A","405B72","095B82","A33237",
        "CCDFEB","DBEDF9","CFE5F4","395F79","FCE3E2","6C8294","689BB3",
        "FAFDFF","C5E2F5","FFFFFF");
    public static readonly DockTheme Eve=new DockTheme("Eve",
        "FFF0E2","462531","735041","8B3617","A12336",
        "EDCEBE","FFDAC1","FFD1B2","885042","FFDCCF","8F6965","D1774A",
        "FFE8CC","F2AE93","FFF1D4");
    public static readonly DockTheme Night=new DockTheme("Night",
        "102846","F0F7FF","B4CCE7","FFDBA3","FFBDB4",
        "314C6C","204268","294D76","C4DEF7","523345","778FAE","87BFE9",
        "234E7F","0C2345","B9DCFF");
    public static DockTheme FromPhase(string phase){
        return phase=="Night"?Night:phase=="Eve"?Eve:Day;
    }
}
