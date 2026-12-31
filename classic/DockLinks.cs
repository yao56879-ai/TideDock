using System;
using System.IO;
using System.Text;
using System.Linq;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Web.Script.Serialization;
using System.Windows.Forms;

// This is the complete saved entry. No shell commands or shortcut arguments are copied.
public sealed class DockLink {
    public string Id {get;set;}
    public string Name {get;set;}
    public bool Divider {get;set;}
    public string Picture {get;set;}
    public DockLink Copy(){return (DockLink)MemberwiseClone();}
    public override string ToString(){return Name;}
    public static DockLink FileLink(string path){
        if(!LocalProgram(path)||!File.Exists(path))throw new ArgumentException("请选择本机的 .exe 程序或 .lnk 快捷方式。");
        return new DockLink{Id="file:"+Path.GetFullPath(path),Name=Path.GetFileNameWithoutExtension(path)};
    }
    public static bool LocalProgram(string path){
        if(String.IsNullOrEmpty(path)||path.Length<4||!Char.IsLetter(path[0])||path[1]!=':'||path[2]!='\\')return false;
        return path.EndsWith(".exe",StringComparison.OrdinalIgnoreCase)||path.EndsWith(".lnk",StringComparison.OrdinalIgnoreCase);
    }
    public string Source(){
        if(Id.StartsWith("app:"))return "Windows 应用";
        if(Id.StartsWith("file:"))return Id.EndsWith(".lnk",StringComparison.OrdinalIgnoreCase)?"快捷方式":"本地程序";
        return "系统入口";
    }
    public bool Missing(){return Id.StartsWith("file:")&&!File.Exists(Id.Substring(5));}
}

sealed class IconSettings {
    readonly string file;
    readonly JavaScriptSerializer json=new JavaScriptSerializer{MaxJsonLength=32*1024*1024};
    public bool UsedFallback {get;private set;}
    public IconSettings(string dir){file=Path.Combine(dir,"侧栏图标.json");}
    static void Check(List<DockLink> links){
        if(links==null)throw new InvalidDataException();
        var ids=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach(var l in links){
            if(l==null||String.IsNullOrWhiteSpace(l.Name)||String.IsNullOrEmpty(l.Id)||!ids.Add(l.Id))throw new InvalidDataException("请检查名称和重复的图标。");
            if(!(l.Id.StartsWith("file:")&&DockLink.LocalProgram(l.Id.Substring(5))) &&
               !(l.Id.StartsWith("app:")&&l.Id.Length>4) && !DockCatalog.IsSystem(l.Id))throw new InvalidDataException("不支持的应用入口。");
        }
    }
    public List<DockLink> Read(){
        UsedFallback=false;
        foreach(string path in new[]{file,file+".bak"}){
            if(!File.Exists(path))continue;
            try{
                var data=json.Deserialize<List<DockLink>>(File.ReadAllText(path,Encoding.UTF8));
                Check(data);return data;
            }catch{UsedFallback=true;}
        }
        return DockCatalog.Defaults();
    }
    public void Write(List<DockLink> links){
        Check(links);
        string content=json.Serialize(links);
        string temp=file+".new";
        File.WriteAllText(temp,content,new UTF8Encoding(false));
        if(File.Exists(file))File.Replace(temp,file,UsedFallback?file+".invalid":file+".bak");
        else File.Move(temp,file);
        UsedFallback=false;
    }
}

static class DockCatalog {
    internal class Preset{
        public DockLink Link;
        public string Style,Process;
    }
    static readonly List<Preset> presets=Create();
    static List<Preset> Create(){
        var result=new List<Preset>();
        string desk=Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
        string common=Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory);
        string pin=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),@"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
        string project=Path.Combine(desk,"project");
        Action<string,string,string,string,bool> add=(name,id,process,kind,divide)=>{
            result.Add(new Preset{Link=new DockLink{Id=id.StartsWith("sys:")?id:"file:"+id,Name=name,Divider=divide},Style=kind,Process=process});
        };
        add("此电脑","sys:pc",null,"pc",false);
        add("桌面文件","sys:desktop",null,"files",false);
        string edge=Path.Combine(common,"Microsoft Edge.lnk");
        add("Edge",File.Exists(edge)?edge:Path.Combine(pin,"Microsoft Edge.lnk"),"msedge","light",true);
        add("Clash Verge",Path.Combine(common,"Clash Verge.lnk"),"clash-verge","light",false);
        add("微信",Path.Combine(common,"微信.lnk"),"Weixin","wechat",false);
        add("QQ",Path.Combine(common,"QQ.lnk"),"QQ","light",false);
        add("腾讯会议",Path.Combine(common,"腾讯会议.lnk"),"wemeetapp","light",false);
        add("WPS Office",Path.Combine(pin,"WPS Office.lnk"),"wps|wpp|et|wpscloudsvr|ksolaunch","light",false);
        add("Codex",Path.Combine(desk,"Codex.lnk"),"ChatGPT|Codex","codex",true);
        add("GPT 龙娘",Path.Combine(desk,"GPT龙娘.lnk"),null,"pet",false);
        add("Token 统计",Path.Combine(project,"Codex Token 统计.lnk"),null,"raw",false);
        if(File.Exists(Path.Combine(project,"星栈.lnk")))add("星栈",Path.Combine(project,"星栈.lnk"),null,"raw",false);
        else add("实践操作库",Path.Combine(project,"实践操作库.lnk"),"QOwnNotes","light",false);
        add("LogiCell · Gazebo",Path.Combine(desk,"LogiCell - Gazebo.lnk"),null,"raw",false);
        add("LogiCell · 快速演示",Path.Combine(desk,"LogiCell - 快速演示.lnk"),null,"raw",false);
        add("系统设置","sys:settings","SystemSettings","settings",true);
        add("回收站","sys:bin",null,"bin",false);
        return result;
    }
    public static Preset Find(string id){return presets.FirstOrDefault(p=>String.Equals(p.Link.Id,id,StringComparison.OrdinalIgnoreCase));}
    public static bool IsSystem(string id){return id.StartsWith("sys:")&&Find(id)!=null;}
    public static List<DockLink> Defaults(){return presets.Where(p=>!p.Link.Missing()).Select(p=>p.Link.Copy()).ToList();}
    public static List<DockLink> Copy(IEnumerable<DockLink> list){return list.Select(l=>l.Copy()).ToList();}
    public static string SearchKey(string s){return (s??"").Replace(" ","").Replace("·","").Replace("-","").ToLowerInvariant();}
    public static string MatchKey(string name){
        string n=SearchKey(name);
        switch(n){
            case "microsoftedge":return "edge";
            case "设置":return "系统设置";
            case "codextoken统计":return "token统计";
            case "wechat":return "微信";
            default:return n;
        }
    }
    public static List<DockLink> Choices(){
        var result=Defaults();
        var known=new HashSet<string>(result.Select(l=>MatchKey(l.Name)),StringComparer.OrdinalIgnoreCase);
        var ids=new HashSet<string>(result.Select(l=>l.Id),StringComparer.OrdinalIgnoreCase);
        var extra=new List<DockLink>();
        string desk=Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
        foreach(string dir in new[]{desk,Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory),Path.Combine(desk,"project")}){
            if(!Directory.Exists(dir))continue;
            try{
                foreach(var f in Directory.GetFiles(dir,"*.lnk")){
                    if((File.GetAttributes(f)&(FileAttributes.Hidden|FileAttributes.System))!=0)continue;
                    var item=DockLink.FileLink(f);
                    if(item.Name=="潮汐 Dock" || !ids.Add(item.Id)||!known.Add(MatchKey(item.Name)))continue;
                    extra.Add(item);
                }
            }catch(UnauthorizedAccessException){}catch(IOException){}
        }
        dynamic shell=null,folder=null,items=null;
        try{
            shell=Activator.CreateInstance(Type.GetTypeFromProgID("Shell.Application"));
            folder=shell.NameSpace("shell:AppsFolder");items=folder.Items();
            foreach(dynamic item in items){
                try{
                    string title=item.Name;string id=item.Path;
                    if(String.IsNullOrWhiteSpace(title)||String.IsNullOrWhiteSpace(id)||title=="潮汐 Dock"||known.Contains(MatchKey(title))||!ids.Add("app:"+id))continue;
                    if(Path.IsPathRooted(id)&&!DockLink.LocalProgram(id))continue;
                    extra.Add(new DockLink{Id="app:"+id,Name=title});
                }catch(COMException){}finally{ComFree(item);}
            }
        }finally{ComFree(items);ComFree(folder);ComFree(shell);}
        result.AddRange(extra.OrderBy(t=>t.Name,StringComparer.CurrentCultureIgnoreCase));
        return result;
    }
    public static void RunWindowsApp(string id){
        dynamic shell=null,dir=null,entry=null;
        try{
            shell=Activator.CreateInstance(Type.GetTypeFromProgID("Shell.Application"));
            dir=shell.NameSpace("shell:AppsFolder");entry=dir.ParseName(id);
            if(entry==null||!String.Equals((string)entry.Path,id,StringComparison.OrdinalIgnoreCase))throw new FileNotFoundException();
            entry.InvokeVerb();
        }finally{ComFree(entry);ComFree(dir);ComFree(shell);}
    }
    public static void ComFree(object o){if(o!=null&&Marshal.IsComObject(o))Marshal.ReleaseComObject(o);}
    public static string PictureFromFile(string path){
        using(var input=path.EndsWith(".ico",StringComparison.OrdinalIgnoreCase)?Win.AppImage(path):new Bitmap(path)){
            if(input==null)throw new InvalidDataException();
            using(var b=new Bitmap(256,256,PixelFormat.Format32bppPArgb))
            using(var ms=new MemoryStream()){
                using(var g=Graphics.FromImage(b)){
                    g.InterpolationMode=InterpolationMode.HighQualityBicubic;
                    float scale=248f/Math.Max(input.Width,input.Height);
                    int w=Math.Max(1,(int)Math.Round(input.Width*scale)),h=Math.Max(1,(int)Math.Round(input.Height*scale));
                    g.DrawImage(input,new Rectangle((256-w)/2,(256-h)/2,w,h));
                }
                b.Save(ms,ImageFormat.Png);return Convert.ToBase64String(ms.ToArray());
            }
        }
    }
    public static Bitmap Custom(string pic){
        if(String.IsNullOrEmpty(pic))return null;
        try{using(var ms=new MemoryStream(Convert.FromBase64String(pic)))using(var bmp=new Bitmap(ms))return new Bitmap(bmp);}catch{return null;}
    }
}
