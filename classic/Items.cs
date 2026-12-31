using System;
using System.IO;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Collections.Generic;
using System.Diagnostics;
using System.Windows.Forms;
using System.Runtime.InteropServices;
using System.Reflection;
using System.Linq;

class DockItem {
    public string Label,PathName,ProcessName,Args,AppId;
    public Bitmap Tile;
    public bool Split,Shelf,Manage,NextPage;
    public IntPtr OpenWindow;
    public void Invoke(bool newWindow){
        if(!newWindow && OpenWindow!=IntPtr.Zero && Win.IsWindowVisible(OpenWindow)){Win.Switch(OpenWindow);return;}
        try{
            if(AppId!=null)DockCatalog.RunWindowsApp(AppId);
            else Process.Start(new ProcessStartInfo(PathName,Args??""){UseShellExecute=true});
        }catch(Exception){MessageBox.Show("未能打开「"+Label+"」。请右键选「管理图标」重新选择应用。","潮汐 Dock");}
    }
    public static List<DockItem> Load(){return Make(DockCatalog.Defaults());}
    public static List<DockItem> Make(List<DockLink> links){
        var list=new List<DockItem>();
        if(links.Count==0)list.Add(new DockItem{Label="管理图标",Manage=true,Tile=Art.Draw("add",null)});
        foreach(var link in links){
            var item=Build(link);item.Split=list.Count!=0&&link.Divider;
            list.Add(item);
        }
        return list;
    }
    static string Program(string target){
        if(String.IsNullOrEmpty(target)||!target.EndsWith(".exe",StringComparison.OrdinalIgnoreCase))return null;
        string n=Path.GetFileNameWithoutExtension(target);
        switch(n.ToLowerInvariant()){
            case "explorer":case "python":case "pythonw":case "cmd":case "powershell":case "pwsh":case "wscript":case "rundll32":case "tidedock":return null;
        }
        return n;
    }
    static string ShortcutImage(string path,DockItem item,DockCatalog.Preset preset){
        if(!path.EndsWith(".lnk",StringComparison.OrdinalIgnoreCase)||!File.Exists(path))return path;
        dynamic shell=null,lnk=null;
        try{
            shell=Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));lnk=shell.CreateShortcut(path);
            string exe=lnk.TargetPath;
            if(preset==null&&String.IsNullOrEmpty((string)lnk.Arguments))item.ProcessName=Program(exe);
            string src=Environment.ExpandEnvironmentVariables((string)lnk.IconLocation??"");
            int comma=src.LastIndexOf(',');
            if(comma>=0)src=src.Substring(0,comma);
            src=src.Trim().Trim('"');
            if(preset==null || (preset.Link.Name!="Edge"&&preset.Link.Name!="WPS Office")){
                if(src.EndsWith(".ico",StringComparison.OrdinalIgnoreCase)&&File.Exists(src))return src;
                if(preset==null&&src.Length>0)return path;
            }
            return File.Exists(exe)?exe:path;
        }catch{return path;}
        finally{DockCatalog.ComFree(lnk);DockCatalog.ComFree(shell);}
    }
    public static DockItem Build(DockLink link){
        var item=new DockItem{Label=link.Name,Tile=DockCatalog.Custom(link.Picture)};
        var preset=DockCatalog.Find(link.Id);
        string art=preset!=null?preset.Style:"light";
        if(preset!=null)item.ProcessName=preset.Process;
        if(DockCatalog.IsSystem(link.Id)){
            switch(link.Id){
                case "sys:desktop":item.PathName=Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);item.Shelf=true;break;
                case "sys:settings":item.PathName="ms-settings:";break;
                default:item.PathName=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows),"explorer.exe");
                    item.Args=link.Id=="sys:pc"?"shell:MyComputerFolder":"shell:RecycleBinFolder";break;
            }
            if(item.Tile==null)item.Tile=Art.Draw(art,null);
            return item;
        }
        string source;
        if(link.Id.StartsWith("app:")){
            item.AppId=link.Id.Substring(4);
            item.PathName=source=@"shell:AppsFolder\"+item.AppId;
            if(DockLink.LocalProgram(item.AppId))item.ProcessName=Program(item.AppId);
        }else{
            item.PathName=link.Id.Substring(5);
            if(preset==null)item.ProcessName=Program(item.PathName);
            source=ShortcutImage(item.PathName,item,preset);
        }
        if(item.Tile!=null)return item;
        Bitmap image=null;
        try{image=Win.AppImage(source);}catch{}
        if(image==null&&item.AppId==null&&File.Exists(item.PathName)){
            try{using(Icon icon=Icon.ExtractAssociatedIcon(item.PathName))image=icon.ToBitmap();}catch{}
        }
        using(image)item.Tile=image==null?Art.Draw("dock",null):Art.Draw(art,image);
        return item;
    }
}
static class Art {
    public static Color C(string hex){return ColorTranslator.FromHtml("#"+hex);}
    public static GraphicsPath Round(float x,float y,float w,float h,float r){
        GraphicsPath p=new GraphicsPath();
        p.AddArc(x,y,r*2,r*2,180,90);p.AddArc(x+w-2*r,y,r*2,r*2,270,90);
        p.AddArc(x+w-2*r,y+h-2*r,r*2,r*2,0,90);p.AddArc(x,y+h-2*r,r*2,r*2,90,90);p.CloseFigure();return p;
    }
    static void Gradient(Graphics g,GraphicsPath p,string top,string bottom) {
        using(p)using(var br=new LinearGradientBrush(RectangleF.Inflate(p.GetBounds(),1,1),C(top),C(bottom),80))g.FillPath(br,p);
    }
    static void Fill(Graphics g,string color,params PointF[] pts){using(var b=new SolidBrush(C(color)))g.FillPolygon(b,pts);}
    static PointF P(int x,int y){return new PointF(x,y);}
    public static Bitmap Draw(string kind,Bitmap app) {
        var frame=new Bitmap(256,256,PixelFormat.Format32bppPArgb);
        using(var g=Graphics.FromImage(frame)){
            g.SmoothingMode=SmoothingMode.AntiAlias;g.PixelOffsetMode=PixelOffsetMode.HighQuality;g.InterpolationMode=InterpolationMode.HighQualityBicubic;
            string top="FFFFFF",bottom="DBE8FA";
            if(kind=="dock"){top="0E9FCD";bottom="092D5D";}
            if(kind=="codex"){top="E2FBFF";bottom="9BD7F5";}
            if(kind=="pet"){top="FFF7F0";bottom="FFC1BB";}
            if(kind=="files"){top="FFF3B9";bottom="FF9C21";}
            if(kind=="pc"){top="AEF4FF";bottom="458EEA";}
            if(kind=="settings"){top="EAF1FC";bottom="869DB4";}
            if(kind=="bin"){top="F0FBFF";bottom="B2CEDF";}
            if(kind!="raw"&&kind!="wechat"){
                Gradient(g,Round(5,5,246,246,61),top,bottom);
                using(var outline=Round(7,7,242,242,60))using(var pen=new Pen(Color.FromArgb(125,255,255,255),3))g.DrawPath(pen,outline);
            }
            if(app!=null){
                int size=(kind=="raw"?266:kind=="wechat"?248:kind=="pet"?227:kind=="codex"?212:204);
                g.DrawImage(app,(256-size)/2,(256-size)/2,size,size);
            } else if(kind=="add"||kind=="next"){
                using(var pen=new Pen(C("493952"),15)){
                    pen.StartCap=pen.EndCap=LineCap.Round;
                    if(kind=="add"){g.DrawLine(pen,70,128,186,128);g.DrawLine(pen,128,70,128,186);}
                    else for(int j=-1;j<=1;j++)using(var dot=new SolidBrush(pen.Color))g.FillEllipse(dot,111+55*j,111,34,34);
                }
            } else if(kind=="dock"){
                Gradient(g,Round(25,122,206,77,24),"B1FCFF","479AD1");
                Gradient(g,Round(39,135,41,43,11),"FFFFFF","D5F3FF");
                Gradient(g,Round(176,135,41,43,11),"FFFFFF","D5F3FF");
                Gradient(g,Round(92,64,72,86,19),"FFF4B4","FF8356");
                using(var b=new SolidBrush(C("084678")))g.FillEllipse(b,122,175,12,12);
            } else if(kind=="pc"){
                Gradient(g,Round(110,155,36,49,6),"40658C","E2F3FF");
                Gradient(g,Round(78,195,100,15,7),"FFFFFF","A3C6E9");
                Gradient(g,Round(27,45,202,133,16),"F5FCFF","D6E2F1");
                Gradient(g,Round(34,52,188,110,11),"142944","174A7F");
                Gradient(g,Round(39,57,178,100,7),"2BCBE6","1864C8");
                Fill(g,"1573BC",P(39,147),P(92,106),P(138,132),P(179,101),P(217,125),P(217,150),P(39,150));
                Fill(g,"174D96",P(39,150),P(102,142),P(157,120),P(217,143),P(217,154),P(39,154));
                using(var b=new SolidBrush(C("F1FFFF")))g.FillEllipse(b,147,71,20,20);
            } else if(kind=="files"){
                Gradient(g,Round(31,55,89,66,14),"E89013","E26715");
                Gradient(g,Round(31,73,194,128,17),"F69411","DB6308");
                Gradient(g,Round(45,89,166,76,9),"F8FCFF","BCE8FF");
                Gradient(g,Round(29,108,198,101,17),"FFF688","FFB92B");
                Gradient(g,Round(111,151,93,43,13),"43CEFA","1469C7");
            } else if(kind=="settings"){
                using(var b=new SolidBrush(C("394E68"))){
                    g.TranslateTransform(128,128);
                    for(int i=0;i<10;i++){using(var t=Round(-14,-96,28,54,6))g.FillPath(b,t);g.RotateTransform(36);}
                    g.FillEllipse(b,-78,-78,156,156);g.ResetTransform();
                }
                using(var p=new Pen(C("8FA8BD"),14))g.DrawEllipse(p,72,72,112,112);
                using(var p=new Pen(C("E6EFFB"),16))g.DrawEllipse(p,91,91,74,74);
            } else if(kind=="bin"){
                Fill(g,"698DAD",P(55,74),P(201,74),P(184,213),P(72,213));
                Fill(g,"E9F7FF",P(62,76),P(194,76),P(177,207),P(79,207));
                using(var pen=new Pen(C("77A7C2"),11)){
                    pen.StartCap=pen.EndCap=LineCap.Round;
                    for(int i=-1;i<2;i++)g.DrawLine(pen,128+i*33,109,128+i*27,181);
                }
                Gradient(g,Round(97,40,62,30,12),"7AA5C1","4A7598");
                Gradient(g,Round(43,56,170,27,10),"91C1DD","477394");
            }
        }
        return frame;
    }
}
