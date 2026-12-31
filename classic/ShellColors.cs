using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Windows.Forms;
using System.Web.Script.Serialization;
using Microsoft.Win32;

// Only values used by the native Start and taskbar renderer. Leave app mode,
// transparency, window borders and the user's light palette steps unchanged.
public sealed class ShellPalette {
    const string Personalize=@"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    const string Accent=@"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
    public int Light {get;set;}
    public int Show {get;set;}
    public int Main {get;set;}
    public int Start {get;set;}
    public byte[] Colors {get;set;}
    public void Validate(){
        if(Colors==null || Colors.Length!=32 || (Light!=0&&Light!=1) || (Show!=0&&Show!=1))
            throw new InvalidDataException("无法识别当前 Windows 配色。");
    }
    public static ShellPalette Read(){
        using(var p=Registry.CurrentUser.OpenSubKey(Personalize))
        using(var a=Registry.CurrentUser.OpenSubKey(Accent)){
            var s=new ShellPalette{
                Light=(int)p.GetValue("SystemUsesLightTheme"),Show=(int)p.GetValue("ColorPrevalence"),
                Main=(int)a.GetValue("AccentColorMenu"),Start=(int)a.GetValue("StartColorMenu"),
                Colors=(byte[])a.GetValue("AccentPalette")
            };
            s.Validate();return s;
        }
    }
    // Palette stores R,G,B,0. Menu colors are packed separately as AABBGGRR.
    static int Packed(byte[] bytes,int offset){
        return BitConverter.ToInt32(bytes,offset)|unchecked((int)0xff000000);
    }
    public ShellPalette ForPhase(string phase){
        Validate();
        var s=(ShellPalette)MemberwiseClone();
        s.Colors=(byte[])Colors.Clone();
        if(phase=="Day"){s.Light=1;s.Show=0;return s;}
        int[] ramp;
        if(phase=="Eve")ramp=new[]{0xBA5931,0x954123,0x79351F,0x632A1B};
        else if(phase=="Night")ramp=new[]{0x2A639E,0x1B4174,0x15335F,0x10264B};
        else throw new ArgumentException("Unknown phase");
        s.Light=0;s.Show=1;
        for(int k=0;k<4;k++){
            int offset=(k+3)*4;
            s.Colors[offset]=(byte)(ramp[k]>>16);
            s.Colors[offset+1]=(byte)(ramp[k]>>8);
            s.Colors[offset+2]=(byte)ramp[k];
        }
        s.Main=Packed(s.Colors,12);s.Start=Packed(s.Colors,16);
        return s;
    }
    public bool Same(ShellPalette other){
        return other!=null&&Light==other.Light&&Show==other.Show&&Main==other.Main&&Start==other.Start&&Colors.SequenceEqual(other.Colors);
    }
    public void WriteOver(ShellPalette from){
        Validate();
        if(Same(from))return;
        using(var p=Registry.CurrentUser.OpenSubKey(Personalize,true))
        using(var a=Registry.CurrentUser.OpenSubKey(Accent,true)){
            if(!Colors.SequenceEqual(from.Colors))a.SetValue("AccentPalette",Colors,RegistryValueKind.Binary);
            if(Start!=from.Start)a.SetValue("StartColorMenu",Start,RegistryValueKind.DWord);
            if(Main!=from.Main)a.SetValue("AccentColorMenu",Main,RegistryValueKind.DWord);
            if(Show!=from.Show)p.SetValue("ColorPrevalence",Show,RegistryValueKind.DWord);
            if(Light!=from.Light)p.SetValue("SystemUsesLightTheme",Light,RegistryValueKind.DWord);
        }
        // The broadcast can wait once for every top-level window. Never stall the
        // Dock animation or its exit timer while other applications process it.
        if(Application.MessageLoop)
            System.Threading.ThreadPool.QueueUserWorkItem(_=>TideDesktop.Refresh(90));
        else TideDesktop.Refresh(90);
    }
}
sealed class ShellColors {
    readonly string path;
    string last;
    public ShellColors(string dir){path=Path.Combine(dir,"配色还原.json");}
    public string Last {get{return last;}}
    ShellPalette Backup(){
        if(!File.Exists(path))return null;
        var s=new JavaScriptSerializer().Deserialize<ShellPalette>(File.ReadAllText(path));
        if(s!=null)s.Validate();
        return s;
    }
    void Store(ShellPalette data){
        var text=new JavaScriptSerializer().Serialize(data);
        File.WriteAllText(path,text,new UTF8Encoding(false));
    }
    public void Restore(){
        var before=Backup();
        if(before!=null){
            var now=ShellPalette.Read();
            // Keep a later manual Windows color choice when the user has changed it.
            if(new[]{"Day","Eve","Night"}.Any(x=>before.ForPhase(x).Same(now)))before.WriteOver(now);
            Store(null);
        }
        last=null;
    }
    public void Apply(string phase){
        if(phase==null||phase==last)return;
        if(phase=="off"){Restore();last="off";return;}
        if(SystemInformation.HighContrast)return;
        var current=ShellPalette.Read();
        var baseline=Backup();
        if(baseline!=null&&!new[]{"Day","Eve","Night"}.Any(x=>baseline.ForPhase(x).Same(current)))baseline=null;
        var target=(baseline??current).ForPhase(phase);
        if(!target.Same(current)){
            if(baseline==null)Store(current);
            try{target.WriteOver(current);}
            catch{
                current.WriteOver(ShellPalette.Read());
                throw;
            }
        }
        last=phase;
    }
}
