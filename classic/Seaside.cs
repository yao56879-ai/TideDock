using System;
using System.Collections.Generic;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows.Forms;

public sealed class CoastSettings {
    public string Mode {get;set;}
    public string ColorMode {get;set;}
    public CoastCity City {get;set;}
    public List<CoastCity> Recent {get;set;}
    public SkyReport Weather {get;set;}
    public CoastSettings(){Mode="auto";ColorMode="follow";City=WeatherService.Common[0];Recent=new List<CoastCity>();}
}
sealed class Seaside {
    public static readonly string[] Times={"Day","Eve","Night"};
    public static readonly string[] Skies={"","Mist","Rain","Snow"};
    static readonly string[] TimeLabels={"白天","傍晚","夜间"};
    static readonly string[] SkyLabels={"晴朗","阴雾","雨天","雪天"};
    readonly string root,settingsFile;
    readonly CoastSettings options;
    internal readonly ShellColors Colors;
    bool colorError;
    Task<SkyReport> fetch;
    long nextRequest,lastTick;
    string applied;
    internal DockTheme Theme{get;private set;}
    internal void MatchWallpaper(){
        string scene=null;
        try{scene=CurrentScene();}catch(System.Runtime.InteropServices.COMException){}
        string phase=ColorPhase(scene);
        if(phase!=null)Theme=DockTheme.FromPhase(phase);
    }
    internal void AppliedScene(string scene){
        applied=scene;
        Theme=DockTheme.FromPhase(ColorPhase(scene));
    }
    bool offline,wallError,saveError;
    public Seaside(string baseDirectory){
        root=Directory.GetParent(baseDirectory.TrimEnd(Path.DirectorySeparatorChar)).FullName;
        Colors=new ShellColors(baseDirectory);
        Theme=DockTheme.FromPhase(Phase(DateTime.Now));
        settingsFile=Path.Combine(baseDirectory,"海岸设置.json");
        try{
            if(File.Exists(settingsFile))
               options=new JavaScriptSerializer().Deserialize<CoastSettings>(File.ReadAllText(settingsFile));
        }catch{saveError=true;}
        if(options==null)options=new CoastSettings();
        if(options.ColorMode!="off"&&options.ColorMode!="follow"&&!Times.Contains(options.ColorMode))options.ColorMode="follow";
        if(options.City==null||!options.City.Valid())options.City=WeatherService.Common[0];
        if(options.Recent==null)options.Recent=new List<CoastCity>();
        if(options.Mode!="auto"&&options.Mode!="time"&&options.Mode!="pause"&&!IsScene(options.Mode))options.Mode="auto";
    }
    public static string Phase(DateTime local){
        int minutes=local.Hour*60+local.Minute;
        if(minutes<360||minutes>=1140)return "Night";
        return minutes<990?"Day":"Eve";
    }
    static bool IsScene(string scene){
        return Skies.Any(s=>Times.Any(t=>s+t==scene));
    }
    public static string Resolve(string mode,DateTime local,SkyReport report,long utc){
        if(mode=="pause")return null;
        if(mode!="auto"&&mode!="time"&&IsScene(mode))return mode;
        string sky=(mode=="auto"&&report!=null&&report.Valid(utc))?WeatherService.Sky(report.weather_code.Value):"";
        return sky+Phase(local);
    }
    public static string ColorPhase(string scene){
        if(!IsScene(scene))return null;
        return Times.First(t=>scene.EndsWith(t,StringComparison.Ordinal));
    }
    public static string SceneLabel(string key){
        for(int i=0;i<Times.Length;i++)
            for(int k=0;k<Skies.Length;k++)if(key==Skies[k]+Times[i])return TimeLabels[i]+" · "+SkyLabels[k];
        return "已暂停";
    }
    public static string Paper(string root,string scene,bool primary){
        if(!IsScene(scene))throw new ArgumentException("Unknown scene");
        return Path.Combine(root,"海岸四时","海岸日记",primary?"主屏":"副屏",scene+".png");
    }
    public static void ApplyPair(string folder,string scene){
        var first=Paper(folder,scene,true);var other=Paper(folder,scene,false);
        if(!File.Exists(first)||!File.Exists(other))throw new FileNotFoundException("Missing wallpaper");
        uint count=TideDesktop.Count();
        int active=0;
        for(uint i=0;i<count;i++){
            var r=TideDesktop.Rect(i);
            if(r.right<=r.left||r.bottom<=r.top)continue;
            string desired=r.left==0&&r.top==0?first:other;
            if(!String.Equals(desired,TideDesktop.PathAt(i),StringComparison.OrdinalIgnoreCase)){
                TideDesktop.Set(i,desired);
                if(!String.Equals(desired,TideDesktop.PathAt(i),StringComparison.OrdinalIgnoreCase))throw new IOException();
            }
            active++;
        }
        if(active==0 || active<Screen.AllScreens.Length)throw new IOException("Not all connected screens changed.");
    }
    string CurrentScene(){
        for(uint i=0;i<TideDesktop.Count();i++){
            var r=TideDesktop.Rect(i);
            if(r.right<=r.left||r.bottom<=r.top||r.left!=0||r.top!=0)continue;
            string wall=TideDesktop.PathAt(i);
            foreach(string sky in Skies)foreach(string time in Times){
                string key=sky+time;
                if(String.Equals(wall,Paper(root,key,true),StringComparison.OrdinalIgnoreCase))return key;
            }
        }
        return null;
    }
    void SyncColors(){
        try{
            string target=options.ColorMode;
            if(target=="follow")target=ColorPhase(applied??CurrentScene());
            Colors.Apply(target);
            colorError=false;
        }catch{colorError=true;}
    }
    void SetColors(string mode){
        options.ColorMode=mode;
        Save();
        SyncColors();
    }
    public void ToggleColors(){
        try{SetColors(ShellPalette.Read().Light==1?"Night":"Day");}
        catch{colorError=true;}
    }
    void Save(){
        try{
            File.WriteAllText(settingsFile,new JavaScriptSerializer().Serialize(options),new UTF8Encoding(false));
            saveError=false;
        }catch{saveError=true;}
    }
    public void ScreensChanged(){applied=null;lastTick=0;}
    public void Tick(){
        long now=WeatherService.Now();
        if(now==lastTick)return;
        if(now<lastTick)nextRequest=0;
        bool minute=now/60!=lastTick/60;
        lastTick=now;
        if(options.Mode=="pause"){
            if(minute){
                MatchWallpaper();
                if(Colors.Last==null||colorError)SyncColors();
            }
            return;
        }
        bool changed=false;
        if(fetch!=null&&fetch.IsCompleted){
            try{
                options.Weather=fetch.GetAwaiter().GetResult();offline=false;
                nextRequest=now+1800;Save();
            }catch{offline=true;nextRequest=now+600;}
            fetch=null;changed=true;
        }
        if(options.Mode=="auto"&&fetch==null&&now>=nextRequest){
            fetch=WeatherService.Current(options.City);
        }
        if(!minute&&!changed)return;
        if(fetch!=null&&applied==null&&(options.Weather==null||!options.Weather.Valid(now)))return;
        string key=Resolve(options.Mode,DateTime.Now,options.Weather,now);
        if(key!=applied){
            try{ApplyPair(root,key);AppliedScene(key);wallError=false;}
            catch{wallError=true;return;}
        }
        SyncColors();
    }
    void SetMode(string mode){
        options.Mode=mode;applied=null;lastTick=0;wallError=false;
        if(mode!="auto"){fetch=null;offline=false;}
        else nextRequest=0;
        Save();Tick();
    }
    void SetCity(CoastCity city){
        options.City=city;
        options.Recent.RemoveAll(c=>c==null||c.Key()==city.Key());
        options.Recent.Insert(0,city);
        options.Recent=options.Recent.Take(5).ToList();
        options.Weather=null;fetch=null;offline=false;
        SetMode("auto");
    }
    static ToolStripMenuItem Item(string title,bool selected,Action action){
        var mi=new ToolStripMenuItem(title){Checked=selected};
        mi.Click+=(s,e)=>action();return mi;
    }
    public string Status(){
        if(wallError)return "壁纸暂不可用，请检查图片目录";
        if(saveError)return "设置暂未保存";
        if(options.Mode=="pause")return "已暂停";
        if(options.Mode=="time")return "仅按时间";
        if(options.Mode!="auto")return "固定画面";
        bool good=options.Weather!=null&&options.Weather.Valid(WeatherService.Now());
        if(!good)return fetch!=null?"正在更新天气":"天气暂不可用，按时间切换";
        return WeatherService.Describe(options.Weather.weather_code.Value)+"  "+WeatherService.LocalTime(options.Weather.time)+(offline?"  缓存":"");
    }
    public string WallpaperLabel{get{return options.Mode=="pause"?"已暂停":applied==null?"正在更新":SceneLabel(applied);}}
    public string SystemLabel{
        get{
            string[] names={"晨光浅色","晚霞暖色","夜海深蓝"};
            int index=Array.IndexOf(Times,Colors.Last);
            return colorError?"暂未生效":SystemInformation.HighContrast?"高对比度":options.ColorMode=="off"?"已关闭":index<0?"等待壁纸":names[index];
        }
    }
    public void Menu(ContextMenuStrip menu,Control panel,Rectangle area,float factor){
        var papers=TideMenu.Group("桌面壁纸",WallpaperLabel,"wall");
        menu.Items.Add(papers);
        var choices=papers.DropDownItems;
        choices.Add(new ToolStripMenuItem(options.City.Name+"  ·  "+Status()){Enabled=false});
        choices.Add(new ToolStripSeparator());
        choices.Add(Item("跟随时间和天气",options.Mode=="auto",()=>SetMode("auto")));
        choices.Add(Item("只跟随时间",options.Mode=="time",()=>SetMode("time")));
        choices.Add(Item("暂停，保留当前壁纸",options.Mode=="pause",()=>SetMode("pause")));
        choices.Add(new ToolStripSeparator());
        for(int i=0;i<Times.Length;i++){
            var group=new ToolStripMenuItem("固定为"+TimeLabels[i]){DropDownDirection=ToolStripDropDownDirection.Left};
            choices.Add(group);
            for(int k=0;k<Skies.Length;k++){
                string key=Skies[k]+Times[i];
                group.DropDownItems.Add(Item(SkyLabels[k],options.Mode==key,()=>SetMode(key)));
            }
        }
        choices.Add(new ToolStripSeparator());
        choices.Add(Item("立即更新天气",false,()=>SetMode("auto")));
        choices.Add(new ToolStripMenuItem("天气数据  ·  Open-Meteo"){Enabled=false});
        var cityList=TideMenu.Group("天气城市",options.City.Name,"pin");
        menu.Items.Add(cityList);
        var seen=new HashSet<string>();
        foreach(var option in new[]{options.City}.Concat(options.Recent).Concat(WeatherService.Common)){
            if(option==null||!option.Valid()||!seen.Add(option.Key()))continue;
            var city=option;
            string name=city.Name;
            if(!WeatherService.Common.Any(c=>c.Key()==city.Key())&&city.Region!=null)name=city.ToString();
            cityList.DropDownItems.Add(Item(name,city.Key()==options.City.Key(),()=>SetCity(city)));
        }
        cityList.DropDownItems.Add(new ToolStripSeparator());
        cityList.DropDownItems.Add(Item("搜索其他城市…",false,()=>panel.BeginInvoke(new Action(()=>{
            using(var dialog=new CitySearch(area,factor)){
                if(dialog.ShowDialog()==DialogResult.OK&&dialog.Chosen!=null)SetCity(dialog.Chosen);
            }
        }))));
        string[] names={"晨光浅色","晚霞暖色","夜海深蓝"};
        var theme=TideMenu.Group("任务栏和开始菜单",SystemLabel,"color");
        menu.Items.Add(theme);
        var tones=theme.DropDownItems;
        tones.Add(Item("跟随壁纸",options.ColorMode=="follow",()=>SetColors("follow")));
        tones.Add(new ToolStripSeparator());
        for(int i=0;i<Times.Length;i++){
            string phase=Times[i];
            tones.Add(Item("固定为"+names[i],options.ColorMode==phase,()=>SetColors(phase)));
        }
        tones.Add(new ToolStripSeparator());
        tones.Add(Item("关闭联动并还原配色",options.ColorMode=="off",()=>SetColors("off")));
        if(colorError)tones.Add(new ToolStripMenuItem("未能应用配色，请检查系统个性化设置"){Enabled=false});
        menu.Items.Add(new ToolStripSeparator());
    }
}
